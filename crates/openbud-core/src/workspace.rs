//! The browser receives relative names and small text previews only. OpenCode
//! has its own separate tool policy. No arbitrary absolute paths are accepted.
use anyhow::{ensure, Result};
use cap_std::{ambient_authority, fs::Dir};
use serde_json::{json, Value};
use std::{io::Read, path::Path};

fn visible(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let name = lower.as_str();
    !name.is_empty()
        && !name.starts_with('.')
        && !name.starts_with("openbud.db")
        && !name.ends_with([' ', '.'])
        && !name.chars().any(char::is_control)
        && !name.contains(['/', '\\', ':'])
        && !matches!(
            name,
            "node_modules" | "target" | "api-token.txt" | "engine.lock" | "openbud.db"
        )
        && ![".key", ".pem", ".p12", ".pfx", ".env"]
            .iter()
            .any(|ext| name.ends_with(ext))
}
pub fn inspect(root: &Path, path: &str, access: &str) -> Result<Value> {
    ensure!(
        matches!(access, "browse" | "preview"),
        "File browsing is disabled"
    );
    let root = Dir::open_ambient_dir(root, ambient_authority())?;
    let mut location = std::path::PathBuf::new();
    if !path.is_empty() {
        for segment in path.split('/') {
            ensure!(visible(segment), "Invalid workspace path");
            location.push(segment);
            ensure!(
                !root.symlink_metadata(&location)?.is_symlink(),
                "Links cannot be opened"
            );
        }
    }
    let dir = if path.is_empty() {
        root
    } else if root.metadata(&location)?.is_dir() {
        root.open_dir(&location)?
    } else {
        ensure!(access == "preview", "Enable text previews to read a file");
        let meta = root.metadata(&location)?;
        ensure!(
            meta.is_file() && meta.len() <= 131072,
            "Only regular text files up to 128 KiB can be previewed"
        );
        let mut content = String::new();
        root.open(&location)?
            .take(131073)
            .read_to_string(&mut content)?;
        ensure!(
            content.len() <= 131072 && !content.contains('\0'),
            "Not a small text file"
        );
        return Ok(json!({"content":content}));
    };
    let mut items = vec![];
    for entry in dir.entries()? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let kind = entry.file_type()?;
        if visible(&name) && (kind.is_file() || kind.is_dir()) {
            items.push((!kind.is_dir(), name));
            if items.len() > 500 {
                break;
            }
        }
    }
    items.sort();
    let more = items.len() > 500;
    let entries: Vec<_> = items
        .into_iter()
        .take(500)
        .map(|(file, name)| json!({"name":name,"directory":!file}))
        .collect();
    Ok(json!({"entries":entries,"truncated":more}))
}

#[test]
fn browse_and_preview_are_distinct() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("hello.txt"), "Hello").unwrap();
    assert!(inspect(dir, "", "off").is_err());
    assert!(inspect(dir, "hello.txt", "browse").is_err());
    assert!(inspect(dir, "../hello.txt", "preview").is_err());
    assert_eq!(
        inspect(dir, "hello.txt", "preview").unwrap()["content"],
        "Hello"
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("hello.txt"), dir.join("alias")).unwrap();
        assert!(inspect(dir, "alias", "preview").is_err());
    }
}

use crate::OpenBudEngine;
use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};

async fn fingerprint(root: String, path: String) -> Result<String> {
    tokio::task::spawn_blocking(move || {
        let value = inspect(Path::new(&root), &path, "preview")?;
        let text = value["content"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Select a text file"))?;
        Ok(format!("{:x}", Sha256::digest(text.as_bytes())))
    })
    .await?
}

impl OpenBudEngine {
    pub fn watch(&self, id: &str) -> Result<Option<Value>> {
        Ok(self
            .db
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT path,routine_id FROM file_watch WHERE agent_id=?1",
                [id],
                |row| Ok(json!({"path":row.get::<_,String>(0)?,"routine":row.get::<_,String>(1)?})),
            )
            .optional()?)
    }
    pub async fn set_watch(&self, id: &str, path: String, routine: String) -> Result<()> {
        if path.is_empty() {
            self.db
                .conn
                .lock()
                .unwrap()
                .execute("DELETE FROM file_watch WHERE agent_id=?1", [id])?;
            return Ok(());
        }
        ensure!(
            self.db.controls(id)?.files == "preview",
            "Enable text previews first"
        );
        let agent = self
            .db
            .get_agent(id)?
            .ok_or_else(|| anyhow::anyhow!("Bud unavailable"))?;
        let hash = fingerprint(self.resolve_workspace(&agent).await, path.clone()).await?;
        let n=self.db.conn.lock().unwrap().execute("INSERT OR REPLACE INTO file_watch(agent_id,path,routine_id,digest,last_fire)
 SELECT a.id,?2,r.id,?4,0 FROM agents a JOIN routines r ON a.id=r.agent_id JOIN bud_controls c ON c.agent_id=a.id
 WHERE a.id=?1 AND r.id=?3 AND r.enabled=1 AND a.workspace_path=?5 AND json_extract(c.value,'$.files')='preview'",params![id,path,routine,hash,agent.workspace_path])?;
        ensure!(n == 1, "Choose an enabled routine for this workspace");
        Ok(())
    }
    pub(crate) async fn scan_watches(&self) -> Result<()> {
        let entries = {
            let conn = self.db.conn.lock().unwrap();
            let mut stmt=conn.prepare("SELECT w.agent_id,w.path,w.routine_id,w.digest FROM file_watch w JOIN routines r ON r.id=w.routine_id WHERE r.enabled=1 AND w.last_fire<=unixepoch()-60")?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for (id, path, routine, old) in entries {
            let Some(agent) = self.db.get_agent(&id)? else {
                continue;
            };
            let Ok(hash) = fingerprint(self.resolve_workspace(&agent).await, path.clone()).await
            else {
                continue;
            };
            if hash == old {
                continue;
            }
            // Claim before dispatch. A revoked watch or a paused routine must never launch.
            let n=self.db.conn.lock().unwrap().execute("UPDATE file_watch SET digest=?1,last_fire=unixepoch() WHERE agent_id=?2 AND path=?3 AND routine_id=?4 AND digest=?5 AND EXISTS(SELECT 1 FROM routines WHERE id=?4 AND enabled=1)",params![hash,id,path,routine,old])?;
            if n == 1 && self.fire_routine_trigger(&routine).await.is_err() {
                self.db.conn.lock().unwrap().execute("UPDATE file_watch SET digest=?1 WHERE agent_id=?2 AND path=?3 AND routine_id=?4 AND digest=?5",params![old,id,path,routine,hash])?;
            }
        }
        Ok(())
    }
}
