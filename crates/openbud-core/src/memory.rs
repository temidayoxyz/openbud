use crate::models::MemoryFile;
use anyhow::{bail, Result};
use chrono::Utc;
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const ALLOWED_MEMORY_FILES: &[&str] = &["profile.md", "goals.md", "projects.md", "learnings.md"];
/// Hard cap on injected memory context per prompt (ranked sections).
pub const MEMORY_CONTEXT_BUDGET_CHARS: usize = 6000;
/// Bounded growth for consolidated learnings per scope.
const MAX_LEARNINGS_BYTES: usize = 32 * 1024;
const RECENT_BONUS_DAYS: i64 = 7;

/// File-backed memory with two scopes:
/// - shared user scope at `<dir>/` (profile/goals/projects/learnings)
/// - per-agent scope at `<dir>/agents/<agent_id>/` (same four files)
///
/// Context assembly (`context_for`) ranks sections by relevance to the
/// current prompt, prefers agent-scoped and recent material, and hard-caps
/// total injected size — instead of dumping every file into every prompt.
#[derive(Clone)]
pub struct MemoryStore {
    dir: PathBuf,
    writes: Arc<Mutex<()>>,
}

struct Section {
    scope_label: String,
    file: String,
    heading: String,
    body: String,
    updated_at: String,
    score: i64,
    order: usize,
}

impl MemoryStore {
    pub fn new(dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&dir)?;
        let store = Self {
            dir,
            writes: Arc::default(),
        };
        store.ensure_defaults_in(&store.dir.clone())?;
        Ok(store)
    }

    fn ensure_defaults_in(&self, dir: &Path) -> Result<()> {
        let defaults = [
            ("profile.md", "# User Profile & Preferences\n"),
            ("goals.md", "# Persistent Goals\n"),
            ("projects.md", "# Active Projects\n"),
            ("learnings.md", "# Dreaming & Consolidated Learnings\n"),
        ];

        for (name, content) in defaults {
            let path = dir.join(name);
            if !path.exists() {
                std::fs::write(path, content)?;
            }
        }
        Ok(())
    }

    fn scope_dir(&self, agent_id: Option<&str>) -> Result<PathBuf> {
        match agent_id {
            None => Ok(self.dir.clone()),
            Some(id) => {
                validate_agent_id(id)?;
                let d = self.dir.join("agents").join(id);
                std::fs::create_dir_all(&d)?;
                self.ensure_defaults_in(&d)?;
                Ok(d)
            }
        }
    }

    fn scope_label(agent_id: Option<&str>) -> String {
        if agent_id.is_some() {
            "agent".to_string()
        } else {
            "user".to_string()
        }
    }

    /// Shared user-scope files (backwards-compatible entry point).
    pub fn list(&self) -> Result<Vec<MemoryFile>> {
        self.list_for(None)
    }

    pub fn list_for(&self, agent_id: Option<&str>) -> Result<Vec<MemoryFile>> {
        let dir = self.scope_dir(agent_id)?;
        let mut files = Vec::new();
        for &name in ALLOWED_MEMORY_FILES {
            let path = dir.join(name);
            let content = std::fs::read_to_string(&path)?;
            files.push(MemoryFile {
                name: name.to_string(),
                content,
                updated_at: mtime_rfc3339(&path),
                scope: Self::scope_label(agent_id),
                agent_id: agent_id.map(|s| s.to_string()),
            });
        }
        Ok(files)
    }

    pub fn write(&self, name: &str, content: &str, agent_id: Option<&str>) -> Result<MemoryFile> {
        let _guard = self.writes.lock().unwrap();
        self.replace_file(name, content, agent_id)
    }

    fn replace_file(
        &self,
        name: &str,
        content: &str,
        agent_id: Option<&str>,
    ) -> Result<MemoryFile> {
        if !ALLOWED_MEMORY_FILES.contains(&name) {
            bail!("Unsupported memory file: {}", name);
        }
        let dir = self.scope_dir(agent_id)?;
        let path = dir.join(name);
        // Write beside the target so rename is atomic on the same filesystem.
        let tmp = dir.join(format!(".{}.tmp", uuid::Uuid::new_v4()));
        let mut file = std::fs::File::create_new(&tmp)?;
        let result = (|| -> std::io::Result<()> {
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&tmp, &path)
        })();
        if let Err(error) = result {
            let _ = std::fs::remove_file(tmp);
            return Err(error.into());
        }
        Ok(MemoryFile {
            name: name.to_string(),
            content: content.to_string(),
            updated_at: Utc::now().to_rfc3339(),
            scope: Self::scope_label(agent_id),
            agent_id: agent_id.map(|s| s.to_string()),
        })
    }

    pub fn read_file(&self, agent_id: Option<&str>, name: &str) -> String {
        if !ALLOWED_MEMORY_FILES.contains(&name) {
            return String::new();
        }
        match self.scope_dir(agent_id) {
            Ok(dir) => std::fs::read_to_string(dir.join(name)).unwrap_or_default(),
            Err(_) => String::new(),
        }
    }

    pub fn file_updated_at(&self, agent_id: Option<&str>, name: &str) -> Option<String> {
        if !ALLOWED_MEMORY_FILES.contains(&name) {
            return None;
        }
        let dir = self.scope_dir(agent_id).ok()?;
        let path = dir.join(name);
        std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok())
            .map(|t| chrono::DateTime::<Utc>::from(t).to_rfc3339())
    }

    /// Append one consolidation section to an agent's learnings.md, trimming
    /// the oldest sections so the file stays bounded.
    pub fn append_learnings(
        &self,
        agent_id: &str,
        heading: &str,
        body: &str,
    ) -> Result<MemoryFile> {
        let _guard = self.writes.lock().unwrap();
        let existing =
            std::fs::read_to_string(self.scope_dir(Some(agent_id))?.join("learnings.md"))?;
        let mut combined = existing.trim_end().to_string();
        if !combined.is_empty() {
            combined.push_str("\n\n");
        }
        combined.push_str(&format!("## {heading}\n{}\n", body.trim()));
        while combined.len() > MAX_LEARNINGS_BYTES {
            match drop_oldest_section(&combined) {
                Some(trimmed) => combined = trimmed,
                None => break,
            }
        }
        self.replace_file("learnings.md", &combined, Some(agent_id))
    }

    /// Ranked, bounded context assembly for one agent: agent-scoped sections
    /// preferred, relevance to `query` weighted heavily, recent files get a
    /// small bonus. Every section carries provenance (scope, file, heading,
    /// updated date). Total output is capped at `budget_chars`.
    pub fn context_for(&self, agent_id: &str, query: &str, budget_chars: usize) -> String {
        let terms = query_terms(query);
        let mut sections: Vec<Section> = Vec::new();
        let mut order = 0usize;
        for (scope_id, scope_label, scope_bonus) in
            [(Some(agent_id), "agent", 2i64), (None, "user", 0i64)]
        {
            let Ok(dir) = self.scope_dir(scope_id) else {
                continue;
            };
            for &name in ALLOWED_MEMORY_FILES {
                let path = dir.join(name);
                let content = std::fs::read_to_string(&path).unwrap_or_default();
                if content.trim().is_empty() {
                    continue;
                }
                let updated_at = mtime_rfc3339(&path);
                let recent_bonus = if is_recent(&path) { 1 } else { 0 };
                for (heading, body) in split_sections(&content) {
                    if body.trim().is_empty() && heading.trim().is_empty() {
                        continue;
                    }
                    let heading_l = heading.to_lowercase();
                    let body_l = body.to_lowercase();
                    let mut score = scope_bonus + recent_bonus;
                    for term in &terms {
                        score += 3 * count_occurrences(&heading_l, term).min(3) as i64;
                        score += count_occurrences(&body_l, term).min(5) as i64;
                    }
                    sections.push(Section {
                        scope_label: scope_label.to_string(),
                        file: name.to_string(),
                        heading,
                        body,
                        updated_at: updated_at.clone(),
                        score,
                        order,
                    });
                    order += 1;
                }
            }
        }
        sections.sort_by(|a, b| b.score.cmp(&a.score).then(a.order.cmp(&b.order)));

        let mut out = String::from("## Persistent Memory (ranked, bounded)\n");
        for (i, s) in sections.iter().enumerate() {
            let rendered = format!(
                "### [{}] {} § {} (updated {})\n{}\n",
                s.scope_label,
                s.file,
                s.heading.trim(),
                s.updated_at,
                s.body.trim()
            );
            if i == 0 {
                let room = budget_chars.saturating_sub(out.len());
                if rendered.len() > room && room > 64 {
                    out.push_str(&rendered[..floor_char_boundary(&rendered, room)]);
                    out.push_str("\n…(truncated)");
                } else {
                    out.push_str(&rendered);
                }
                continue;
            }
            if out.len() + rendered.len() + 2 > budget_chars {
                continue;
            }
            out.push('\n');
            out.push_str(&rendered);
        }
        out
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

fn validate_agent_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        bail!("Invalid agent id for memory scope: {id:?}");
    }
    Ok(())
}

fn mtime_rfc3339(path: &Path) -> String {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .map(|t| chrono::DateTime::<Utc>::from(t).to_rfc3339())
        .unwrap_or_else(|_| Utc::now().to_rfc3339())
}

fn is_recent(path: &Path) -> bool {
    let Ok(modified) = std::fs::metadata(path).and_then(|m| m.modified()) else {
        return false;
    };
    let modified: chrono::DateTime<Utc> = modified.into();
    Utc::now().signed_duration_since(modified).num_days() <= RECENT_BONUS_DAYS
}

fn query_terms(query: &str) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 3)
        .filter(|t| seen.insert(t.to_string()))
        .map(|t| t.to_string())
        .collect()
}

fn count_occurrences(haystack: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    haystack.matches(needle).count()
}

fn split_sections(content: &str) -> Vec<(String, String)> {
    let mut sections: Vec<(String, String)> = Vec::new();
    let mut heading = "(intro)".to_string();
    let mut body = String::new();
    for line in content.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            if !body.trim().is_empty() || sections.is_empty() {
                sections.push((heading.clone(), body.clone()));
            }
            heading = h.trim().to_string();
            body = String::new();
        } else {
            body.push_str(line);
            body.push('\n');
        }
    }
    if !body.trim().is_empty() || sections.is_empty() {
        sections.push((heading, body));
    }
    sections
}

/// Drop the oldest `##` section (keeping the intro) to bound growth.
fn drop_oldest_section(content: &str) -> Option<String> {
    let sections = split_sections(content);
    if sections.len() < 2 {
        return None;
    }
    let mut out = sections[0].1.trim_end().to_string();
    for (heading, body) in sections.iter().skip(2) {
        out.push_str(&format!("\n\n## {heading}\n{}", body.trim_end()));
    }
    out.push('\n');
    Some(out)
}

fn floor_char_boundary(s: &str, max: usize) -> usize {
    if max >= s.len() {
        return s.len();
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_for_ranks_relevant_and_bounds() {
        let tmp = tempfile::TempDir::new().unwrap();
        let store = MemoryStore::new(tmp.path().join("memory")).unwrap();
        store
            .write(
                "projects.md",
                "# Projects\n\n## Rust backend\n\nThe Rust backend uses SQLite WAL for storage.",
                Some("agent-1"),
            )
            .unwrap();
        store
            .write(
                "projects.md",
                "# Projects\n\n## Cooking\n\nPasta water ratio one liter per hundred grams.",
                None,
            )
            .unwrap();
        let ctx = store.context_for("agent-1", "how does the Rust backend store data?", 6000);
        assert!(ctx.contains("Rust backend"), "ctx: {ctx}");
        assert!(ctx.len() <= 6000, "ctx len {} exceeds budget", ctx.len());
        assert!(ctx.contains("[agent]"), "provenance scopes expected: {ctx}");
        let pos_rust = ctx.find("Rust backend").unwrap();
        if let Some(pos_cook) = ctx.find("Cooking") {
            assert!(pos_rust < pos_cook, "relevant section must rank first");
        }
    }

    #[test]
    fn context_for_respects_small_budget() {
        let tmp = tempfile::TempDir::new().unwrap();
        let store = MemoryStore::new(tmp.path().join("memory")).unwrap();
        let ctx = store.context_for("agent-1", "anything at all", 400);
        assert!(ctx.len() <= 400 + 32, "len {} over tiny budget", ctx.len());
    }

    #[test]
    fn invalid_agent_id_rejected() {
        let tmp = tempfile::TempDir::new().unwrap();
        let store = MemoryStore::new(tmp.path().join("memory")).unwrap();
        assert!(store.list_for(Some("../evil")).is_err());
        assert!(store.list_for(Some("a/b")).is_err());
    }

    #[test]
    fn learnings_trimmed_to_bound() {
        let tmp = tempfile::TempDir::new().unwrap();
        let store = MemoryStore::new(tmp.path().join("memory")).unwrap();
        let big = "x".repeat(20_000);
        store
            .append_learnings("a1", "Dreaming Pass (1)", &big)
            .unwrap();
        let f = store
            .append_learnings("a1", "Dreaming Pass (2)", &big)
            .unwrap();
        assert!(
            f.content.len() <= MAX_LEARNINGS_BYTES + 1024,
            "learnings grew to {} bytes",
            f.content.len()
        );
        assert!(f.content.contains("Dreaming Pass (2)"));
        assert_eq!(f.scope, "agent");
        assert_eq!(f.agent_id.as_deref(), Some("a1"));
    }

    #[test]
    fn agent_scope_is_isolated_from_user_scope() {
        let tmp = tempfile::TempDir::new().unwrap();
        let store = MemoryStore::new(tmp.path().join("memory")).unwrap();
        store
            .write(
                "profile.md",
                "# Mine\n\nAgent secret preference.",
                Some("agent-9"),
            )
            .unwrap();
        let user_files = store.list_for(None).unwrap();
        assert!(
            user_files
                .iter()
                .all(|f| !f.content.contains("Agent secret")),
            "user scope must not see agent memory"
        );
        let agent_files = store.list_for(Some("agent-9")).unwrap();
        assert!(agent_files
            .iter()
            .any(|f| f.content.contains("Agent secret")));
    }
}
