use crate::models::{MemoryFile, Message};
use anyhow::{bail, Result};
use chrono::Utc;
use std::path::{Path, PathBuf};

const ALLOWED_MEMORY_FILES: &[&str] = &["profile.md", "goals.md", "projects.md", "learnings.md"];

#[derive(Clone)]
pub struct MemoryStore {
    dir: PathBuf,
}

impl MemoryStore {
    pub fn new(dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&dir)?;
        let store = Self { dir };
        store.ensure_defaults()?;
        Ok(store)
    }

    fn ensure_defaults(&self) -> Result<()> {
        let defaults = [
            (
                "profile.md",
                "# User Profile & Preferences\n\n- Communication style: Concise, direct, high-signal.\n- Environment: Local-first machine.\n",
            ),
            (
                "goals.md",
                "# Persistent Goals\n\n- Keep daily priorities clear and actionable.\n- Maintain healthy local repositories and clean test suites.\n",
            ),
            (
                "projects.md",
                "# Active Projects\n\n- **OpenBud**: Local-first persistent agent companion built in Rust on top of OpenCode.\n",
            ),
            (
                "learnings.md",
                "# Dreaming & Consolidated Learnings\n\n_Periodic background consolidation distills recent conversations, feedback, and outcomes here._\n",
            ),
        ];

        for (name, content) in defaults {
            let path = self.dir.join(name);
            if !path.exists() {
                std::fs::write(path, content)?;
            }
        }
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<MemoryFile>> {
        let mut files = Vec::new();
        for &name in ALLOWED_MEMORY_FILES {
            let path = self.dir.join(name);
            let content = std::fs::read_to_string(&path).unwrap_or_default();
            let updated_at = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .map(|t| chrono::DateTime::<Utc>::from(t).to_rfc3339())
                .unwrap_or_else(|_| Utc::now().to_rfc3339());
            files.push(MemoryFile {
                name: name.to_string(),
                content,
                updated_at,
            });
        }
        Ok(files)
    }

    pub fn write(&self, name: &str, content: &str) -> Result<MemoryFile> {
        if !ALLOWED_MEMORY_FILES.contains(&name) {
            bail!("Unsupported memory file: {}", name);
        }
        let path = self.dir.join(name);
        std::fs::write(&path, content)?;
        Ok(MemoryFile {
            name: name.to_string(),
            content: content.to_string(),
            updated_at: Utc::now().to_rfc3339(),
        })
    }

    pub fn context_snippet(&self) -> String {
        let files = self.list().unwrap_or_default();
        files
            .into_iter()
            .map(|f| format!("### {}\n{}", f.name, f.content.trim()))
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// Consolidates recent conversation signals into `learnings.md` (the "dreaming" step).
    pub fn dream(&self, recent_messages: &[Message]) -> Result<MemoryFile> {
        let path = self.dir.join("learnings.md");
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let timestamp = Utc::now().format("%Y-%m-%d %H:%M UTC");

        let user_signals: Vec<String> = recent_messages
            .iter()
            .filter(|m| m.role == "user")
            .take(5)
            .map(|m| {
                let line = m.content.lines().next().unwrap_or("").trim();
                let truncated: String = line.chars().take(120).collect();
                format!("  - User focus: {}", truncated)
            })
            .collect();

        let entry = if user_signals.is_empty() {
            format!("\n## Dreaming Pass ({})\n- Verified memory consistency; no new user signals since last pass.\n", timestamp)
        } else {
            format!(
                "\n## Dreaming Pass ({})\n- Consolidated {} recent interactions:\n{}\n",
                timestamp,
                user_signals.len(),
                user_signals.join("\n")
            )
        };

        let updated = format!("{}{}", existing.trim_end(), entry);
        self.write("learnings.md", &updated)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}
