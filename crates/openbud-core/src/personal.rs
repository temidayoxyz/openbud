use crate::{
    db::Database,
    models::{ServerEvent, TaskItem},
    OpenBudEngine,
};
use anyhow::{ensure, Result};
use chrono::{DateTime, Timelike, Utc};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

pub(crate) const SCHEMA:&str="
CREATE TABLE IF NOT EXISTS bud_controls(agent_id TEXT PRIMARY KEY REFERENCES agents(id), value TEXT NOT NULL);
CREATE TRIGGER IF NOT EXISTS reset_file_access AFTER UPDATE OF workspace_path ON agents WHEN OLD.workspace_path IS NOT NEW.workspace_path BEGIN UPDATE bud_controls SET value=json_set(value,'$.files','off') WHERE agent_id=NEW.id; END;
CREATE TABLE IF NOT EXISTS file_watch(agent_id TEXT PRIMARY KEY REFERENCES agents(id),path TEXT NOT NULL,routine_id TEXT NOT NULL REFERENCES routines(id),digest TEXT NOT NULL,last_fire INTEGER NOT NULL);
CREATE TRIGGER IF NOT EXISTS revoke_watch AFTER UPDATE OF value ON bud_controls WHEN json_extract(NEW.value,'$.files')!='preview' BEGIN DELETE FROM file_watch WHERE agent_id=NEW.agent_id; END;
CREATE TABLE IF NOT EXISTS preferences(agent_id TEXT REFERENCES agents(id),topic TEXT,value TEXT NOT NULL,proposal TEXT,PRIMARY KEY(agent_id,topic));
CREATE TABLE IF NOT EXISTS followups(id TEXT PRIMARY KEY,agent_id TEXT REFERENCES agents(id),title TEXT NOT NULL,due INTEGER NOT NULL,state TEXT NOT NULL DEFAULT 'pending');
CREATE INDEX IF NOT EXISTS followup_due ON followups(state,due);
CREATE TABLE IF NOT EXISTS checkpoints(run_id TEXT PRIMARY KEY REFERENCES runs(id),request TEXT NOT NULL,phase TEXT NOT NULL,workspace TEXT NOT NULL);
";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Controls {
    pub notifications: bool,
    pub follow_ups: bool,
    pub learn: bool,
    pub timezone: String,
    pub quiet_start: u8,
    pub quiet_end: u8,
    pub files: String,
}
impl Default for Controls {
    fn default() -> Self {
        Self {
            notifications: false,
            follow_ups: false,
            learn: false,
            timezone: "UTC".into(),
            quiet_start: 22,
            quiet_end: 8,
            files: "off".into(),
        }
    }
}
impl Controls {
    pub fn quiet(&self, now: DateTime<Utc>) -> bool {
        let Ok(tz) = self.timezone.parse::<chrono_tz::Tz>() else {
            return true;
        };
        let h = now.with_timezone(&tz).hour() as u8;
        if self.quiet_start <= self.quiet_end {
            (self.quiet_start..self.quiet_end).contains(&h)
        } else {
            h >= self.quiet_start || h < self.quiet_end
        }
    }
}
#[derive(Serialize, Debug)]
pub struct Preference {
    pub topic: String,
    pub value: String,
    pub proposal: Option<String>,
}
#[derive(Serialize, Debug)]
pub struct FollowUp {
    pub id: String,
    pub title: String,
    pub due: i64,
}

impl Database {
    pub fn controls(&self, id: &str) -> Result<Controls> {
        let raw: Option<String> = self
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT value FROM bud_controls WHERE agent_id=?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match raw {
            Some(s) => serde_json::from_str(&s)?,
            None => Controls::default(),
        })
    }
    pub fn set_controls(&self, id: &str, c: &Controls) -> Result<()> {
        ensure!(
            c.timezone.parse::<chrono_tz::Tz>().is_ok() && c.quiet_start < 24 && c.quiet_end < 24,
            "Invalid time zone or quiet hours"
        );
        ensure!(
            matches!(c.files.as_str(), "off" | "browse" | "preview"),
            "Unknown file access level"
        );
        self.conn.lock().unwrap().execute("INSERT INTO bud_controls VALUES(?1,?2) ON CONFLICT(agent_id) DO UPDATE SET value=excluded.value",params![id,serde_json::to_string(c)?])?;
        Ok(())
    }
    pub fn preferences(&self, id: &str) -> Result<Vec<Preference>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT topic,value,proposal FROM preferences WHERE agent_id=?1 ORDER BY rowid DESC",
        )?;
        let rows = stmt.query_map([id], |r| {
            Ok(Preference {
                topic: r.get(0)?,
                value: r.get(1)?,
                proposal: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn decide(&self, id: &str, topic: &str, action: &str) -> Result<()> {
        let query=match action{
        "accept"=>"UPDATE preferences SET value=proposal,proposal=NULL WHERE agent_id=?1 AND topic=?2 AND proposal IS NOT NULL",
        "keep"=>"UPDATE preferences SET proposal=NULL WHERE agent_id=?1 AND topic=?2",
        "forget"=>"DELETE FROM preferences WHERE agent_id=?1 AND topic=?2",
        _=>anyhow::bail!("Unknown decision")
    };
        ensure!(
            self.conn.lock().unwrap().execute(query, [id, topic])? == 1,
            "Preference no longer available"
        );
        Ok(())
    }
    pub fn followups(&self, id: &str) -> Result<Vec<FollowUp>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id,title,due FROM followups WHERE agent_id=?1 AND state='pending' ORDER BY due",
        )?;
        let rows = stmt.query_map([id], |r| {
            Ok(FollowUp {
                id: r.get(0)?,
                title: r.get(1)?,
                due: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn dismiss_followup(&self, id: &str, key: &str) -> Result<()> {
        ensure!(self.conn.lock().unwrap().execute("UPDATE followups SET state='dismissed' WHERE agent_id=?1 AND id=?2 AND state='pending'",[id,key])?==1,"Follow-up no longer pending");
        Ok(())
    }

    // Only explicit first-person declarations from a user's own single-line turn.
    // Never promote assistant output, tool output or text copied from a document.
    pub fn observe(
        &self,
        id: &str,
        message_id: &str,
        content: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let c = self.controls(id)?;
        let text = content.trim();
        if text.len() > 300 || text.lines().count() != 1 {
            return Ok(());
        }
        let lower = text.to_lowercase();
        if ["password", "secret", "api key", "token", "private key"]
            .iter()
            .any(|s| lower.contains(s))
        {
            return Ok(());
        }
        let conn = self.conn.lock().unwrap();
        if c.learn {
            let topic = if let Some(s) = lower
                .strip_prefix("my ")
                .and_then(|s| s.split_once(" is "))
                .map(|x| x.0)
            {
                Some(s)
            } else if lower.starts_with("i prefer ") {
                Some(
                    if lower.contains("answer")
                        || lower.contains("repl")
                        || lower.contains("response")
                    {
                        "response style"
                    } else {
                        "preference"
                    },
                )
            } else {
                None
            };
            if let Some(topic) =
                topic.filter(|t| !t.is_empty() && t.len() <= 48 && !text.ends_with('?'))
            {
                conn.execute("INSERT INTO preferences(agent_id,topic,value) VALUES(?1,?2,?3)
                ON CONFLICT(agent_id,topic) DO UPDATE SET proposal=CASE WHEN value=excluded.value THEN NULL ELSE excluded.value END",params![id,topic,text])?;
            }
        }
        if c.follow_ups {
            let delay = if let Some(rest) = lower.strip_prefix("remind me in ") {
                let mut parts = rest.split_whitespace();
                let n = parts
                    .next()
                    .and_then(|s| s.parse::<i64>().ok())
                    .unwrap_or(0);
                let unit = match parts.next() {
                    Some("minute" | "minutes") => 60,
                    Some("hour" | "hours") => 3600,
                    Some("day" | "days") => 86400,
                    _ => 0,
                };
                n.saturating_mul(unit)
            } else if ["i need to ", "i plan to ", "i will ", "i'll "]
                .iter()
                .any(|s| lower.starts_with(s))
            {
                86400
            } else {
                0
            };
            if (60..=31536000).contains(&delay) {
                conn.execute(
                    "INSERT OR IGNORE INTO followups(id,agent_id,title,due) VALUES(?1,?2,?3,?4)",
                    params![message_id, id, text, now.timestamp() + delay],
                )?;
            }
        }
        Ok(())
    }
    fn due_tasks(&self, now: DateTime<Utc>) -> Result<Vec<TaskItem>> {
        let mut tasks = vec![];
        for agent in self.list_agents()? {
            let id = &agent.id;
            let c = self.controls(id)?;
            if !c.follow_ups || c.quiet(now) {
                continue;
            }
            let mut conn = self.conn.lock().unwrap();
            let tx = conn.transaction()?;
            // One check-in per active goal, after a day. A resolved task stays resolved.
            tx.execute(
                "INSERT OR IGNORE INTO followups(id,agent_id,title,due)
          SELECT 'goal:'||id,agent_id,'Review goal: '||title,unixepoch(created_at)+86400 FROM goals
          WHERE agent_id=?1 AND status='active' AND progress<100",
                [id],
            )?;
            tx.execute("UPDATE followups SET state='dismissed' WHERE agent_id=?1 AND id LIKE 'goal:%' AND NOT EXISTS(SELECT 1 FROM goals g WHERE 'goal:'||g.id=followups.id AND g.status='active' AND g.progress<100)",[id])?;
            let stamp = now.to_rfc3339();
            let rows = {
                let mut stmt=tx.prepare("SELECT id,title FROM followups WHERE agent_id=?1 AND state='pending' AND due<=?2 ORDER BY due LIMIT 3")?;
                let rows = stmt.query_map(params![id, now.timestamp()], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            };
            for (key, title) in rows {
                let item = TaskItem {
                    id: uuid::Uuid::new_v4().to_string(),
                    agent_id: id.clone(),
                    title,
                    subtitle: "Follow-up · Review or resolve".into(),
                    bucket: "needs_input".into(),
                    created_at: stamp.clone(),
                    updated_at: stamp.clone(),
                };
                tx.execute("INSERT INTO tasks(id,agent_id,title,subtitle,bucket,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?6)",params![item.id,id,item.title,item.subtitle,item.bucket,stamp])?;
                tx.execute("UPDATE followups SET state='sent' WHERE id=?1", [key])?;
                tasks.push(item);
            }
            tx.commit()?;
        }
        Ok(tasks)
    }
}
impl OpenBudEngine {
    pub fn check_followups(&self) -> Result<()> {
        if self.db.is_kill_switch_paused()? {
            return Ok(());
        }
        for item in self.db.due_tasks(Utc::now())? {
            let _ = self.events.send(ServerEvent::TaskUpdated(item));
        }
        Ok(())
    }
    pub fn notification(&self, event: &ServerEvent) -> Option<&'static str> {
        let (id, body) = match event {
            ServerEvent::ApprovalUpdated(a) if a.status == "pending" => (
                &a.agent_id,
                "A Bud needs your approval. Open chat to review.",
            ),
            ServerEvent::TaskUpdated(t)
                if t.bucket == "needs_input" && t.subtitle.starts_with("Follow-up") =>
            {
                (&t.agent_id, "A follow-up is ready in Tasks.")
            }
            ServerEvent::RunUpdated(r) if r.status == "failed" => {
                (&r.agent_id, "A run failed. Open Runs to review.")
            }
            ServerEvent::RunUpdated(r) if r.status == "succeeded" && r.routine_id.is_some() => {
                (&r.agent_id, "A routine finished. Open Tasks to review.")
            }
            _ => return None,
        };
        let controls = self.db.controls(id).ok()?;
        (controls.notifications && !controls.quiet(Utc::now())).then_some(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn consent_conflicts_and_quiet_hours_survive_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("state.db");
        let db = Database::open(&path).unwrap();
        db.install_test_agents();
        let id = "chief-of-staff";
        let now = DateTime::parse_from_rfc3339("2026-05-01T23:00:00Z")
            .unwrap()
            .to_utc();
        db.observe(id, "0", "I prefer short replies", now).unwrap();
        assert!(db.preferences(id).unwrap().is_empty());
        db.set_controls(
            id,
            &Controls {
                follow_ups: true,
                learn: true,
                ..Default::default()
            },
        )
        .unwrap();
        db.observe(id, "1", "I prefer short replies", now).unwrap();
        db.observe(id, "2", "I prefer long answers", now).unwrap();
        db.observe(id, "3", "Remind me in 2 minutes to pack", now)
            .unwrap();
        drop(db);
        let db = Database::open(&path).unwrap();
        let p = &db.preferences(id).unwrap()[0];
        assert_eq!(p.value, "I prefer short replies");
        assert_eq!(p.proposal.as_deref(), Some("I prefer long answers"));
        db.decide(id, "response style", "accept").unwrap();
        assert_eq!(
            db.preferences(id).unwrap()[0].value,
            "I prefer long answers"
        );
        assert!(db
            .due_tasks(now + chrono::Duration::minutes(5))
            .unwrap()
            .is_empty());
        assert_eq!(
            db.due_tasks(now + chrono::Duration::hours(10))
                .unwrap()
                .len(),
            1
        );
        assert!(db
            .due_tasks(now + chrono::Duration::hours(11))
            .unwrap()
            .is_empty());
    }
}
