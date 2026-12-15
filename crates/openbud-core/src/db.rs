use crate::models::*;
use anyhow::Result;
use chrono::{Duration, Utc};
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.migrate()?;
        db.seed_if_empty()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS agents (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                role TEXT NOT NULL,
                avatar_emoji TEXT NOT NULL,
                avatar_color TEXT NOT NULL,
                system_prompt TEXT NOT NULL,
                workspace_path TEXT NOT NULL,
                opencode_session_id TEXT,
                status TEXT NOT NULL,
                unread_count INTEGER NOT NULL DEFAULT 0,
                last_message_preview TEXT NOT NULL DEFAULT '',
                last_active_at TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                agent_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                card_type TEXT,
                card_payload TEXT,
                created_at TEXT NOT NULL,
                FOREIGN KEY(agent_id) REFERENCES agents(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS goals (
                id TEXT PRIMARY KEY,
                agent_id TEXT NOT NULL,
                title TEXT NOT NULL,
                target_metric TEXT NOT NULL,
                status TEXT NOT NULL,
                progress INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                FOREIGN KEY(agent_id) REFERENCES agents(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS routines (
                id TEXT PRIMARY KEY,
                agent_id TEXT NOT NULL,
                title TEXT NOT NULL,
                schedule_label TEXT NOT NULL,
                interval_seconds INTEGER NOT NULL,
                prompt TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                last_run_at TEXT,
                next_run_at TEXT NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY(agent_id) REFERENCES agents(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS tasks (
                id TEXT PRIMARY KEY,
                agent_id TEXT NOT NULL,
                title TEXT NOT NULL,
                subtitle TEXT NOT NULL,
                bucket TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                FOREIGN KEY(agent_id) REFERENCES agents(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS approvals (
                id TEXT PRIMARY KEY,
                agent_id TEXT NOT NULL,
                title TEXT NOT NULL,
                description TEXT NOT NULL,
                action_kind TEXT NOT NULL,
                payload TEXT NOT NULL,
                status TEXT NOT NULL,
                created_at TEXT NOT NULL,
                resolved_at TEXT,
                FOREIGN KEY(agent_id) REFERENCES agents(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS connectors (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                category TEXT NOT NULL,
                description TEXT NOT NULL,
                connected INTEGER NOT NULL DEFAULT 0,
                scope TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS audit_logs (
                id TEXT PRIMARY KEY,
                agent_id TEXT,
                event_type TEXT NOT NULL,
                summary TEXT NOT NULL,
                details TEXT,
                created_at TEXT NOT NULL
            );
            ",
        )?;
        migrate_v2(&conn)?;
        Ok(())
    }

    fn seed_if_empty(&self) -> Result<()> {
        let count: i64 = {
            let conn = self.conn.lock().unwrap();
            conn.query_row("SELECT COUNT(*) FROM agents", [], |r| r.get(0))?
        };
        if count > 0 {
            return Ok(());
        }

        let now = Utc::now();
        let now_s = now.to_rfc3339();
        let in_1h = (now + Duration::hours(1)).to_rfc3339();
        let in_6h = (now + Duration::hours(6)).to_rfc3339();
        let in_24h = (now + Duration::hours(24)).to_rfc3339();

        let agents = vec![
            (
                "chief-of-staff",
                "Chief of Staff",
                "Coordinates goals, daily digests & priorities",
                "🟣",
                "#7C5CFF",
                "You are Chief of Staff, a calm, proactive persistent companion. Help the user stay on top of priorities, summarize workspace activity, and coordinate other OpenBud companions.",
                "needs_input",
                1_i64,
                "Morning priorities digest ready — 1 action needs your approval.",
            ),
            (
                "code-watcher",
                "Code Watcher",
                "Monitors local repos, tests & PR readiness",
                "🟢",
                "#10B981",
                "You are Code Watcher, a persistent engineering companion running on OpenCode. You inspect repositories, check git status, run tests when asked, and surface concise diffs.",
                "idle",
                0_i64,
                "Watching local workspace. All checks clean.",
            ),
            (
                "research-muse",
                "Research Muse",
                "Deep dives, synthesis & long-term memory notes",
                "🟠",
                "#F59E0B",
                "You are Research Muse, a thoughtful research companion. You synthesize articles, organize notes in memory, and keep track of ongoing reading goals.",
                "idle",
                0_i64,
                "Saved notes on Building Persistent Agents to memory.",
            ),
            (
                "inbox-triage",
                "Inbox & Tasks",
                "Triages follow-ups, reminders & routines",
                "🔵",
                "#3B82F6",
                "You are Inbox & Tasks, a structured companion that tracks open loops, reminders, and scheduled follow-ups.",
                "idle",
                0_i64,
                "3 routines active. Next sweep at 6:00 PM.",
            ),
        ];

        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR IGNORE INTO settings (key, value) VALUES ('kill_switch_paused', 'false')",
            [],
        )?;

        for (id, name, role, emoji, color, prompt, status, unread, preview) in &agents {
            conn.execute(
                "INSERT INTO agents (id, name, role, avatar_emoji, avatar_color, system_prompt, workspace_path, opencode_session_id, status, unread_count, last_message_preview, last_active_at, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8, ?9, ?10, ?11, ?11)",
                params![id, name, role, emoji, color, prompt, ".", status, unread, preview, now_s],
            )?;
        }

        // Seed initial conversation for Chief of Staff
        let msg1_id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO messages (id, agent_id, role, content, card_type, card_payload, created_at)
             VALUES (?1, 'chief-of-staff', 'assistant', ?2, 'digest', ?3, ?4)",
            params![
                msg1_id,
                "Good afternoon! I'm your local Chief of Staff running on OpenBud + OpenCode. Your memory workspace is initialized and routines are standing by.",
                serde_json::json!({
                    "title": "Workspace Ready",
                    "items": [
                        "4 persistent companions configured",
                        "File-backed memory initialized (profile, goals, projects, learnings)",
                        "OpenCode runtime bridge ready for local sessions"
                    ]
                })
                .to_string(),
                now_s
            ],
        )?;

        let approval_id = Uuid::new_v4().to_string();
        let msg2_id = Uuid::new_v4().to_string();
        let approval_payload = serde_json::json!({
            "approvalId": approval_id,
            "title": "Run initial workspace health & git status check",
            "description": "Allow Code Watcher to inspect the local workspace directory and record baseline project context in memory/projects.md.",
            "actionKind": "shell",
            "status": "pending"
        });
        conn.execute(
            "INSERT INTO approvals (id, agent_id, title, description, action_kind, payload, status, created_at)
             VALUES (?1, 'chief-of-staff', ?2, ?3, 'shell', ?4, 'pending', ?5)",
            params![
                approval_id,
                "Run initial workspace health & git status check",
                "Allow Code Watcher to inspect the local workspace directory and record baseline project context in memory/projects.md.",
                approval_payload.to_string(),
                now_s
            ],
        )?;
        conn.execute(
            "INSERT INTO messages (id, agent_id, role, content, card_type, card_payload, created_at)
             VALUES (?1, 'chief-of-staff', 'assistant', ?2, 'approval', ?3, ?4)",
            params![
                msg2_id,
                "Before I run my first automated workspace scan, please confirm this action:",
                approval_payload.to_string(),
                now_s
            ],
        )?;

        // Seed goals
        let goals = vec![
            (
                "chief-of-staff",
                "Keep daily priorities & open loops clear",
                "0 unresolved blockers",
                "active",
                65_i64,
            ),
            (
                "code-watcher",
                "Maintain zero failing tests across local repos",
                "100% passing checks",
                "active",
                80_i64,
            ),
            (
                "research-muse",
                "Consolidate architecture notes into long-term memory",
                "Weekly dreaming digest",
                "active",
                45_i64,
            ),
        ];
        for (agent_id, title, metric, status, progress) in goals {
            conn.execute(
                "INSERT INTO goals (id, agent_id, title, target_metric, status, progress, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![Uuid::new_v4().to_string(), agent_id, title, metric, status, progress, now_s],
            )?;
        }

        // Seed routines
        let routines = vec![
            ("chief-of-staff", "Morning briefing", "Every day at 8:00 AM", 86400_i64, "Summarize active goals, pending approvals, and top 3 priorities for today.", true, &in_24h),
            ("code-watcher", "Workspace health sweep", "Every 6 hours", 21600_i64, "Check workspace status and summarize any modified or untracked files.", true, &in_6h),
            ("research-muse", "Memory dreaming consolidation", "Every 24 hours", 86400_i64, "Review recent conversations and distill durable preferences and project facts into memory/learnings.md.", true, &in_24h),
            ("inbox-triage", "Open loops check-in", "Every 1 hour", 3600_i64, "Check if any tasks have been waiting in Needs Input for over 4 hours.", false, &in_1h),
        ];
        for (agent_id, title, label, interval, prompt, enabled, next_run) in routines {
            conn.execute(
                "INSERT INTO routines (id, agent_id, title, schedule_label, interval_seconds, prompt, enabled, last_run_at, next_run_at, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8, ?9)",
                params![Uuid::new_v4().to_string(), agent_id, title, label, interval, prompt, if enabled { 1 } else { 0 }, next_run, now_s],
            )?;
        }

        // Seed tasks (Duet / Spark style)
        let tasks = vec![
            (
                "chief-of-staff",
                "Initial workspace scan",
                "Needs input · Approve baseline workspace check",
                "needs_input",
            ),
            (
                "research-muse",
                "Persistent Agents architecture brief",
                "Ready for review · Synthesized 4 core pillars",
                "ready_for_review",
            ),
            (
                "code-watcher",
                "OpenCode runtime heartbeat",
                "Working · Monitoring local serve daemon",
                "working",
            ),
        ];
        for (agent_id, title, subtitle, bucket) in tasks {
            conn.execute(
                "INSERT INTO tasks (id, agent_id, title, subtitle, bucket, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![
                    Uuid::new_v4().to_string(),
                    agent_id,
                    title,
                    subtitle,
                    bucket,
                    now_s
                ],
            )?;
        }

        // Seed connectors (Muse style)
        let connectors = vec![
            (
                "opencode-local",
                "OpenCode Runtime",
                "Runtime",
                "Local OpenCode HTTP daemon (`opencode serve`) for sessions, tools & subagents",
                true,
                "local:4096",
            ),
            (
                "local-fs",
                "Local Workspace Files",
                "Filesystem",
                "Scoped read/write access to your configured project directory & memory/",
                true,
                "workspace",
            ),
            (
                "git-cli",
                "Git & Repository Context",
                "Developer",
                "Read-only branch, status, and diff inspection in local repositories",
                true,
                "read-only",
            ),
            (
                "github-mcp",
                "GitHub (MCP)",
                "Developer",
                "Issues, PRs, and repository notifications via MCP",
                false,
                "disconnected",
            ),
            (
                "gmail-mcp",
                "Gmail & Calendar (MCP)",
                "Productivity",
                "Read-only digests and drafted replies with approval gate",
                false,
                "disconnected",
            ),
        ];
        for (id, name, category, desc, connected, scope) in connectors {
            conn.execute(
                "INSERT INTO connectors (id, name, category, description, connected, scope)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    name,
                    category,
                    desc,
                    if connected { 1 } else { 0 },
                    scope
                ],
            )?;
        }

        conn.execute(
            "INSERT INTO audit_logs (id, agent_id, event_type, summary, details, created_at)
             VALUES (?1, NULL, 'system_init', 'OpenBud local workspace initialized', 'Seeded 4 persistent companions, routines, goals, and memory files.', ?2)",
            params![Uuid::new_v4().to_string(), now_s],
        )?;

        Ok(())
    }

    pub fn is_kill_switch_paused(&self) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let val: String = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'kill_switch_paused'",
                [],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| "false".to_string());
        Ok(val == "true")
    }

    pub fn set_kill_switch_paused(&self, paused: bool) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('kill_switch_paused', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![if paused { "true" } else { "false" }],
        )?;
        Ok(())
    }

    pub fn list_agents(&self) -> Result<Vec<Agent>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, role, avatar_emoji, avatar_color, system_prompt, workspace_path, opencode_session_id, status, unread_count, last_message_preview, last_active_at, created_at, model
             FROM agents ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Agent {
                id: r.get(0)?,
                name: r.get(1)?,
                role: r.get(2)?,
                avatar_emoji: r.get(3)?,
                avatar_color: r.get(4)?,
                system_prompt: r.get(5)?,
                workspace_path: r.get(6)?,
                opencode_session_id: r.get(7)?,
                status: r.get(8)?,
                unread_count: r.get(9)?,
                last_message_preview: r.get(10)?,
                last_active_at: r.get(11)?,
                created_at: r.get(12)?,
                model: r.get(13)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn get_agent(&self, id: &str) -> Result<Option<Agent>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, role, avatar_emoji, avatar_color, system_prompt, workspace_path, opencode_session_id, status, unread_count, last_message_preview, last_active_at, created_at, model
             FROM agents WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map([id], |r| {
            Ok(Agent {
                id: r.get(0)?,
                name: r.get(1)?,
                role: r.get(2)?,
                avatar_emoji: r.get(3)?,
                avatar_color: r.get(4)?,
                system_prompt: r.get(5)?,
                workspace_path: r.get(6)?,
                opencode_session_id: r.get(7)?,
                status: r.get(8)?,
                unread_count: r.get(9)?,
                last_message_preview: r.get(10)?,
                last_active_at: r.get(11)?,
                created_at: r.get(12)?,
                model: r.get(13)?,
            })
        })?;
        Ok(rows.next().transpose()?)
    }

    pub fn create_agent(&self, req: CreateAgentRequest) -> Result<Agent> {
        let now = Utc::now().to_rfc3339();
        let id = Uuid::new_v4().to_string();
        let agent = Agent {
            id: id.clone(),
            name: req.name,
            role: req.role.clone(),
            avatar_emoji: req.avatar_emoji.unwrap_or_else(|| "✨".to_string()),
            avatar_color: req.avatar_color.unwrap_or_else(|| "#6366F1".to_string()),
            system_prompt: req.system_prompt.unwrap_or_else(|| {
                format!("You are a persistent OpenBud companion. Role: {}", req.role)
            }),
            workspace_path: req.workspace_path.unwrap_or_else(|| ".".to_string()),
            model: req.model,
            opencode_session_id: None,
            status: "idle".to_string(),
            unread_count: 0,
            last_message_preview: "Ready to help.".to_string(),
            last_active_at: now.clone(),
            created_at: now,
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO agents (id, name, role, avatar_emoji, avatar_color, system_prompt, workspace_path, opencode_session_id, status, unread_count, last_message_preview, last_active_at, created_at, model)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                agent.id,
                agent.name,
                agent.role,
                agent.avatar_emoji,
                agent.avatar_color,
                agent.system_prompt,
                agent.workspace_path,
                agent.opencode_session_id,
                agent.status,
                agent.unread_count,
                agent.last_message_preview,
                agent.last_active_at,
                agent.created_at
                ,agent.model
            ],
        )?;
        Ok(agent)
    }

    pub fn update_agent_runtime(
        &self,
        agent_id: &str,
        status: &str,
        session_id: Option<&str>,
        preview: Option<&str>,
        unread_delta: i64,
    ) -> Result<Option<Agent>> {
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "UPDATE agents
                 SET status = ?2,
                     opencode_session_id = COALESCE(?3, opencode_session_id),
                     last_message_preview = COALESCE(?4, last_message_preview),
                     unread_count = MAX(0, unread_count + ?5),
                     last_active_at = ?6
                 WHERE id = ?1",
                params![agent_id, status, session_id, preview, unread_delta, now],
            )?;
        }
        self.get_agent(agent_id)
    }

    /// Forget a provider session id (e.g. the server that owned it was
    /// restarted and no longer knows it). Next turn creates a fresh session.
    pub fn clear_agent_session(&self, agent_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE agents SET opencode_session_id = NULL WHERE id = ?1",
            [agent_id],
        )?;
        Ok(())
    }

    pub fn mark_agent_read(&self, agent_id: &str) -> Result<Option<Agent>> {
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "UPDATE agents SET unread_count = 0 WHERE id = ?1",
                [agent_id],
            )?;
        }
        self.get_agent(agent_id)
    }

    pub fn list_messages(&self, agent_id: &str) -> Result<Vec<Message>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, agent_id, role, content, card_type, card_payload, created_at
             FROM messages WHERE agent_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([agent_id], |r| {
            let payload_str: Option<String> = r.get(5)?;
            let card_payload = payload_str.and_then(|s| serde_json::from_str(&s).ok());
            Ok(Message {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                role: r.get(2)?,
                content: r.get(3)?,
                card_type: r.get(4)?,
                card_payload,
                created_at: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn recent_messages_for_agent(&self, agent_id: &str, limit: i64) -> Result<Vec<Message>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, agent_id, role, content, card_type, card_payload, created_at
             FROM messages WHERE agent_id = ?1 ORDER BY created_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![agent_id, limit], |r| {
            let payload_str: Option<String> = r.get(5)?;
            let card_payload = payload_str.and_then(|s| serde_json::from_str(&s).ok());
            Ok(Message {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                role: r.get(2)?,
                content: r.get(3)?,
                card_type: r.get(4)?,
                card_payload,
                created_at: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn count_user_messages_since(&self, agent_id: &str, since: &str) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM messages WHERE agent_id = ?1 AND role = 'user' AND created_at > ?2",
            params![agent_id, since],
            |r| r.get(0),
        )?;
        Ok(count)
    }

    pub fn recent_messages_all(&self, limit: i64) -> Result<Vec<Message>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, agent_id, role, content, card_type, card_payload, created_at
             FROM messages ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| {
            let payload_str: Option<String> = r.get(5)?;
            let card_payload = payload_str.and_then(|s| serde_json::from_str(&s).ok());
            Ok(Message {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                role: r.get(2)?,
                content: r.get(3)?,
                card_type: r.get(4)?,
                card_payload,
                created_at: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn add_message(
        &self,
        agent_id: &str,
        role: &str,
        content: &str,
        card_type: Option<&str>,
        card_payload: Option<serde_json::Value>,
    ) -> Result<Message> {
        let now = Utc::now().to_rfc3339();
        let msg = Message {
            id: Uuid::new_v4().to_string(),
            agent_id: agent_id.to_string(),
            role: role.to_string(),
            content: content.to_string(),
            card_type: card_type.map(|s| s.to_string()),
            card_payload: card_payload.clone(),
            created_at: now,
        };
        let payload_str = card_payload.map(|v| v.to_string());
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO messages (id, agent_id, role, content, card_type, card_payload, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![msg.id, msg.agent_id, msg.role, msg.content, msg.card_type, payload_str, msg.created_at],
        )?;
        Ok(msg)
    }

    pub fn list_goals(&self, agent_id: Option<&str>) -> Result<Vec<Goal>> {
        let conn = self.conn.lock().unwrap();
        let query = if agent_id.is_some() {
            "SELECT id, agent_id, title, target_metric, status, progress, created_at FROM goals WHERE agent_id = ?1 ORDER BY created_at DESC"
        } else {
            "SELECT id, agent_id, title, target_metric, status, progress, created_at FROM goals ORDER BY created_at DESC"
        };
        let mut stmt = conn.prepare(query)?;
        let map_row = |r: &rusqlite::Row| {
            Ok(Goal {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                title: r.get(2)?,
                target_metric: r.get(3)?,
                status: r.get(4)?,
                progress: r.get(5)?,
                created_at: r.get(6)?,
            })
        };
        let rows = if let Some(id) = agent_id {
            stmt.query_map([id], map_row)?
        } else {
            stmt.query_map([], map_row)?
        };
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn get_goal(&self, id: &str) -> Result<Option<Goal>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, agent_id, title, target_metric, status, progress, created_at FROM goals WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map([id], |r| {
            Ok(Goal {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                title: r.get(2)?,
                target_metric: r.get(3)?,
                status: r.get(4)?,
                progress: r.get(5)?,
                created_at: r.get(6)?,
            })
        })?;
        Ok(rows.next().transpose()?)
    }

    pub fn update_goal_progress(
        &self,
        id: &str,
        progress: i64,
        status: Option<&str>,
    ) -> Result<Option<Goal>> {
        let clamped = progress.clamp(0, 100);
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "UPDATE goals SET progress = ?2, status = COALESCE(?3, status) WHERE id = ?1",
                params![id, clamped, status],
            )?;
        }
        self.get_goal(id)
    }

    pub fn create_goal(&self, req: CreateGoalRequest) -> Result<Goal> {
        let now = Utc::now().to_rfc3339();
        let goal = Goal {
            id: Uuid::new_v4().to_string(),
            agent_id: req.agent_id,
            title: req.title,
            target_metric: req.target_metric,
            status: "active".to_string(),
            progress: 0,
            created_at: now,
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO goals (id, agent_id, title, target_metric, status, progress, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                goal.id,
                goal.agent_id,
                goal.title,
                goal.target_metric,
                goal.status,
                goal.progress,
                goal.created_at
            ],
        )?;
        Ok(goal)
    }

    pub fn list_routines(&self, agent_id: Option<&str>) -> Result<Vec<Routine>> {
        let conn = self.conn.lock().unwrap();
        let query = if agent_id.is_some() {
            format!("SELECT {ROUTINE_COLUMNS} FROM routines WHERE agent_id = ?1 ORDER BY created_at ASC")
        } else {
            format!("SELECT {ROUTINE_COLUMNS} FROM routines ORDER BY created_at ASC")
        };
        let mut stmt = conn.prepare(&query)?;
        let rows = if let Some(id) = agent_id {
            stmt.query_map([id], routine_from_row)?
        } else {
            stmt.query_map([], routine_from_row)?
        };
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn create_routine(&self, req: CreateRoutineRequest) -> Result<Routine> {
        let now = Utc::now();
        let kind = req
            .schedule_kind
            .clone()
            .filter(|k| !k.trim().is_empty())
            .unwrap_or_else(|| "interval".to_string());
        let interval = req.interval_seconds.max(60);
        let next = crate::scheduler::compute_next_run(
            &kind,
            interval,
            req.schedule_time.as_deref(),
            req.timezone.as_deref(),
            now,
        );
        let label = if req.schedule_label.trim().is_empty() && kind == "daily" {
            format!(
                "Daily at {} ({})",
                req.schedule_time.as_deref().unwrap_or("08:00"),
                req.timezone.as_deref().unwrap_or("UTC")
            )
        } else {
            req.schedule_label
        };
        let routine = Routine {
            id: Uuid::new_v4().to_string(),
            agent_id: req.agent_id,
            title: req.title,
            schedule_label: label,
            interval_seconds: interval,
            prompt: req.prompt,
            enabled: true,
            last_run_at: None,
            next_run_at: next.to_rfc3339(),
            created_at: now.to_rfc3339(),
            schedule_kind: kind,
            schedule_time: req.schedule_time,
            timezone: req.timezone,
            attempts: 0,
            last_error: None,
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO routines (id, agent_id, title, schedule_label, interval_seconds, prompt, enabled, last_run_at, next_run_at, created_at, schedule_kind, schedule_time, timezone, attempts, last_error)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, NULL, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![routine.id, routine.agent_id, routine.title, routine.schedule_label, routine.interval_seconds, routine.prompt, routine.next_run_at, routine.created_at, routine.schedule_kind, routine.schedule_time, routine.timezone, routine.attempts, routine.last_error],
        )?;
        Ok(routine)
    }

    pub fn toggle_routine(&self, id: &str, enabled: bool) -> Result<Option<Routine>> {
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "UPDATE routines SET enabled = ?2 WHERE id = ?1",
                params![id, if enabled { 1 } else { 0 }],
            )?;
        }
        self.get_routine(id)
    }

    pub fn get_routine(&self, id: &str) -> Result<Option<Routine>> {
        let conn = self.conn.lock().unwrap();
        let sql = format!("SELECT {ROUTINE_COLUMNS} FROM routines WHERE id = ?1");
        let mut stmt = conn.prepare(&sql)?;
        let mut rows = stmt.query_map([id], routine_from_row)?;
        Ok(rows.next().transpose()?)
    }

    /// Persist the next scheduled instant plus retry state after a run
    /// finishes (success, failure, or cancellation — engine decides values).
    pub fn set_routine_schedule(
        &self,
        id: &str,
        next_run_at: &str,
        attempts: i64,
        last_error: Option<&str>,
    ) -> Result<Option<Routine>> {
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "UPDATE routines SET last_run_at = ?2, next_run_at = ?3, attempts = ?4, last_error = ?5 WHERE id = ?1",
                params![id, now, next_run_at, attempts, last_error],
            )?;
        }
        self.get_routine(id)
    }

    pub fn has_active_routine_run(&self, routine_id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let n: i64 = conn.query_row(
            "SELECT COUNT(*) FROM runs WHERE routine_id = ?1 AND status IN ('queued', 'running', 'waiting_approval')",
            [routine_id],
            |r| r.get(0),
        )?;
        Ok(n > 0)
    }

    pub fn due_routines(&self) -> Result<Vec<Routine>> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        let sql = format!(
            "SELECT {ROUTINE_COLUMNS} FROM routines WHERE enabled = 1 AND next_run_at <= ?1"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([now], routine_from_row)?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn list_tasks(&self) -> Result<Vec<TaskItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, agent_id, title, subtitle, bucket, created_at, updated_at FROM tasks ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(TaskItem {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                title: r.get(2)?,
                subtitle: r.get(3)?,
                bucket: r.get(4)?,
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn upsert_task(
        &self,
        agent_id: &str,
        title: &str,
        subtitle: &str,
        bucket: &str,
    ) -> Result<TaskItem> {
        let now = Utc::now().to_rfc3339();
        let task = TaskItem {
            id: Uuid::new_v4().to_string(),
            agent_id: agent_id.to_string(),
            title: title.to_string(),
            subtitle: subtitle.to_string(),
            bucket: bucket.to_string(),
            created_at: now.clone(),
            updated_at: now,
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO tasks (id, agent_id, title, subtitle, bucket, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                task.id,
                task.agent_id,
                task.title,
                task.subtitle,
                task.bucket,
                task.created_at,
                task.updated_at
            ],
        )?;
        Ok(task)
    }

    pub fn resolve_task(&self, id: &str, bucket: &str) -> Result<Option<TaskItem>> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE tasks SET bucket = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, bucket, now],
        )?;
        let mut stmt = conn.prepare(
            "SELECT id, agent_id, title, subtitle, bucket, created_at, updated_at FROM tasks WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map([id], |r| {
            Ok(TaskItem {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                title: r.get(2)?,
                subtitle: r.get(3)?,
                bucket: r.get(4)?,
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        })?;
        Ok(rows.next().transpose()?)
    }

    pub fn list_approvals(&self) -> Result<Vec<ApprovalRequest>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, agent_id, title, description, action_kind, payload, status, created_at, resolved_at FROM approvals ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let payload_str: String = r.get(5)?;
            Ok(ApprovalRequest {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                title: r.get(2)?,
                description: r.get(3)?,
                action_kind: r.get(4)?,
                payload: serde_json::from_str(&payload_str).unwrap_or(serde_json::Value::Null),
                status: r.get(6)?,
                created_at: r.get(7)?,
                resolved_at: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn resolve_approval(&self, id: &str, status: &str) -> Result<Option<ApprovalRequest>> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE approvals SET status = ?2, resolved_at = ?3 WHERE id = ?1",
            params![id, status, now],
        )?;
        // Also update embedded card payload in messages so inline UI reflects the decision
        let mut stmt = conn.prepare(
            "SELECT id, card_payload FROM messages WHERE card_type = 'approval' AND card_payload LIKE ?1",
        )?;
        let like_pattern = format!("%\"approvalId\":\"{}\"%", id);
        let msg_rows: Vec<(String, String)> = stmt
            .query_map([like_pattern], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        for (msg_id, payload_str) in msg_rows {
            if let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&payload_str) {
                if let Some(obj) = val.as_object_mut() {
                    obj.insert(
                        "status".to_string(),
                        serde_json::Value::String(status.to_string()),
                    );
                }
                conn.execute(
                    "UPDATE messages SET card_payload = ?2 WHERE id = ?1",
                    params![msg_id, val.to_string()],
                )?;
            }
        }

        let mut stmt = conn.prepare(
            "SELECT id, agent_id, title, description, action_kind, payload, status, created_at, resolved_at FROM approvals WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map([id], |r| {
            let payload_str: String = r.get(5)?;
            Ok(ApprovalRequest {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                title: r.get(2)?,
                description: r.get(3)?,
                action_kind: r.get(4)?,
                payload: serde_json::from_str(&payload_str).unwrap_or(serde_json::Value::Null),
                status: r.get(6)?,
                created_at: r.get(7)?,
                resolved_at: r.get(8)?,
            })
        })?;
        Ok(rows.next().transpose()?)
    }

    pub fn list_connectors(&self) -> Result<Vec<Connector>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, category, description, connected, scope FROM connectors ORDER BY connected DESC, name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            let c: i64 = r.get(4)?;
            Ok(Connector {
                id: r.get(0)?,
                name: r.get(1)?,
                category: r.get(2)?,
                description: r.get(3)?,
                connected: c != 0,
                scope: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn toggle_connector(&self, id: &str, connected: bool) -> Result<Option<Connector>> {
        let scope = if connected {
            "local-scoped"
        } else {
            "disconnected"
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE connectors SET connected = ?2, scope = ?3 WHERE id = ?1",
            params![id, if connected { 1 } else { 0 }, scope],
        )?;
        let mut stmt = conn.prepare(
            "SELECT id, name, category, description, connected, scope FROM connectors WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map([id], |r| {
            let c: i64 = r.get(4)?;
            Ok(Connector {
                id: r.get(0)?,
                name: r.get(1)?,
                category: r.get(2)?,
                description: r.get(3)?,
                connected: c != 0,
                scope: r.get(5)?,
            })
        })?;
        Ok(rows.next().transpose()?)
    }

    pub fn add_audit(
        &self,
        agent_id: Option<&str>,
        event_type: &str,
        summary: &str,
        details: Option<&str>,
    ) -> Result<AuditLog> {
        let log = AuditLog {
            id: Uuid::new_v4().to_string(),
            agent_id: agent_id.map(|s| s.to_string()),
            event_type: event_type.to_string(),
            summary: summary.to_string(),
            details: details.map(|s| s.to_string()),
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO audit_logs (id, agent_id, event_type, summary, details, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                log.id,
                log.agent_id,
                log.event_type,
                log.summary,
                log.details,
                log.created_at
            ],
        )?;
        Ok(log)
    }

    pub fn list_audit_logs(&self, limit: i64) -> Result<Vec<AuditLog>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, agent_id, event_type, summary, details, created_at FROM audit_logs ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| {
            Ok(AuditLog {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                event_type: r.get(2)?,
                summary: r.get(3)?,
                details: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    // ----- Durable runs (schema v2) -----

    pub fn create_run(
        &self,
        agent_id: &str,
        kind: &str,
        title: &str,
        routine_id: Option<&str>,
        prompt_preview: &str,
    ) -> Result<Run> {
        let now = Utc::now().to_rfc3339();
        let run = Run {
            id: Uuid::new_v4().to_string(),
            agent_id: agent_id.to_string(),
            kind: kind.to_string(),
            status: "queued".to_string(),
            title: title.to_string(),
            routine_id: routine_id.map(|s| s.to_string()),
            opencode_session_id: None,
            prompt_preview: prompt_preview.to_string(),
            result_preview: String::new(),
            error: None,
            created_at: now.clone(),
            started_at: None,
            finished_at: None,
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO runs (id, agent_id, kind, status, title, routine_id, opencode_session_id, prompt_preview, result_preview, error, created_at, started_at, finished_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                run.id,
                run.agent_id,
                run.kind,
                run.status,
                run.title,
                run.routine_id,
                run.opencode_session_id,
                run.prompt_preview,
                run.result_preview,
                run.error,
                run.created_at,
                run.started_at,
                run.finished_at
            ],
        )?;
        Ok(run)
    }

    pub fn get_run(&self, id: &str) -> Result<Option<Run>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(&format!("SELECT {RUN_COLUMNS} FROM runs WHERE id = ?1"))?;
        let mut rows = stmt.query_map([id], run_from_row)?;
        Ok(rows.next().transpose()?)
    }

    pub fn list_runs(&self, agent_id: Option<&str>, limit: i64) -> Result<Vec<Run>> {
        let conn = self.conn.lock().unwrap();
        let sql = if agent_id.is_some() {
            format!("SELECT {RUN_COLUMNS} FROM runs WHERE agent_id = ?1 ORDER BY created_at DESC LIMIT ?2")
        } else {
            format!("SELECT {RUN_COLUMNS} FROM runs ORDER BY created_at DESC LIMIT ?1")
        };
        let mut stmt = conn.prepare(&sql)?;
        let rows = if let Some(a) = agent_id {
            stmt.query_map(params![a, limit], run_from_row)?
        } else {
            stmt.query_map([limit], run_from_row)?
        };
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn update_run_status(
        &self,
        id: &str,
        status: &str,
        session_id: Option<&str>,
        error: Option<&str>,
        result_preview: Option<&str>,
    ) -> Result<Option<Run>> {
        let now = Utc::now().to_rfc3339();
        let terminal = matches!(status, "succeeded" | "failed" | "interrupted" | "cancelled");
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "UPDATE runs SET
                    status = ?2,
                    opencode_session_id = COALESCE(?3, opencode_session_id),
                    error = COALESCE(?4, error),
                    result_preview = COALESCE(?5, result_preview),
                    started_at = COALESCE(started_at, CASE WHEN ?2 = 'running' THEN ?6 END),
                    finished_at = CASE WHEN ?7 THEN ?6 ELSE finished_at END
                 WHERE id = ?1",
                params![id, status, session_id, error, result_preview, now, terminal],
            )?;
        }
        self.get_run(id)
    }

    pub fn append_run_event(
        &self,
        run_id: &str,
        kind: &str,
        payload: &serde_json::Value,
    ) -> Result<RunEvent> {
        let conn = self.conn.lock().unwrap();
        let seq: i64 = conn.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM run_events WHERE run_id = ?1",
            [run_id],
            |r| r.get(0),
        )?;
        let event = RunEvent {
            id: Uuid::new_v4().to_string(),
            run_id: run_id.to_string(),
            seq,
            kind: kind.to_string(),
            payload: payload.clone(),
            created_at: Utc::now().to_rfc3339(),
        };
        conn.execute(
            "INSERT INTO run_events (id, run_id, seq, kind, payload, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                event.id,
                event.run_id,
                event.seq,
                event.kind,
                serde_json::to_string(payload)?,
                event.created_at
            ],
        )?;
        Ok(event)
    }

    pub fn list_run_events(&self, run_id: &str) -> Result<Vec<RunEvent>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, run_id, seq, kind, payload, created_at FROM run_events WHERE run_id = ?1 ORDER BY seq ASC",
        )?;
        let rows = stmt.query_map([run_id], |r| {
            let payload_str: String = r.get(4)?;
            Ok(RunEvent {
                id: r.get(0)?,
                run_id: r.get(1)?,
                seq: r.get(2)?,
                kind: r.get(3)?,
                payload: serde_json::from_str(&payload_str).unwrap_or(serde_json::Value::Null),
                created_at: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    /// Boot reconciliation: any run left queued/running/waiting by a previous
    /// process was interrupted; mark it so history is truthful. Returns the
    /// interrupted runs so the engine can audit them.
    pub fn interrupt_stale_runs(&self) -> Result<Vec<Run>> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(&format!(
            "SELECT {RUN_COLUMNS} FROM runs WHERE status IN ('queued', 'running', 'waiting_approval') ORDER BY created_at ASC"
        ))?;
        let stale: Vec<Run> = stmt
            .query_map([], run_from_row)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        drop(stmt);
        if !stale.is_empty() {
            conn.execute(
                "UPDATE runs SET status = 'interrupted', finished_at = ?1,
                    error = COALESCE(error, 'Interrupted by application restart')
                 WHERE status IN ('queued', 'running', 'waiting_approval')",
                params![now],
            )?;
        }
        Ok(stale)
    }

    pub fn reset_stale_agent_statuses(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE agents SET status = 'idle' WHERE status IN ('working', 'needs_input')",
            [],
        )?;
        Ok(())
    }

    pub fn create_approval(
        &self,
        agent_id: &str,
        title: &str,
        description: &str,
        action_kind: &str,
        payload: &serde_json::Value,
    ) -> Result<ApprovalRequest> {
        let now = Utc::now().to_rfc3339();
        let req = ApprovalRequest {
            id: Uuid::new_v4().to_string(),
            agent_id: agent_id.to_string(),
            title: title.to_string(),
            description: description.to_string(),
            action_kind: action_kind.to_string(),
            payload: payload.clone(),
            status: "pending".to_string(),
            created_at: now.clone(),
            resolved_at: None,
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO approvals (id, agent_id, title, description, action_kind, payload, status, created_at, resolved_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                req.id,
                req.agent_id,
                req.title,
                req.description,
                req.action_kind,
                serde_json::to_string(payload)?,
                req.status,
                req.created_at,
                req.resolved_at
            ],
        )?;
        Ok(req)
    }

    pub fn get_approval(&self, id: &str) -> Result<Option<ApprovalRequest>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, agent_id, title, description, action_kind, payload, status, created_at, resolved_at
             FROM approvals WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map([id], |r| {
            let payload_str: String = r.get(5)?;
            Ok(ApprovalRequest {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                title: r.get(2)?,
                description: r.get(3)?,
                action_kind: r.get(4)?,
                payload: serde_json::from_str(&payload_str).unwrap_or(serde_json::Value::Null),
                status: r.get(6)?,
                created_at: r.get(7)?,
                resolved_at: r.get(8)?,
            })
        })?;
        Ok(rows.next().transpose()?)
    }

    pub fn list_pending_approvals_before(&self, before: &str) -> Result<Vec<ApprovalRequest>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, agent_id, title, description, action_kind, payload, status, created_at, resolved_at
             FROM approvals WHERE status = 'pending' AND created_at <= ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([before], |r| {
            let payload_str: String = r.get(5)?;
            Ok(ApprovalRequest {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                title: r.get(2)?,
                description: r.get(3)?,
                action_kind: r.get(4)?,
                payload: serde_json::from_str(&payload_str).unwrap_or(serde_json::Value::Null),
                status: r.get(6)?,
                created_at: r.get(7)?,
                resolved_at: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }
}

const ROUTINE_COLUMNS: &str = "id, agent_id, title, schedule_label, interval_seconds, prompt, enabled, last_run_at, next_run_at, created_at, schedule_kind, schedule_time, timezone, attempts, last_error";

fn routine_from_row(r: &rusqlite::Row) -> rusqlite::Result<Routine> {
    let en: i64 = r.get(6)?;
    Ok(Routine {
        id: r.get(0)?,
        agent_id: r.get(1)?,
        title: r.get(2)?,
        schedule_label: r.get(3)?,
        interval_seconds: r.get(4)?,
        prompt: r.get(5)?,
        enabled: en != 0,
        last_run_at: r.get(7)?,
        next_run_at: r.get(8)?,
        created_at: r.get(9)?,
        schedule_kind: r.get(10)?,
        schedule_time: r.get(11)?,
        timezone: r.get(12)?,
        attempts: r.get(13)?,
        last_error: r.get(14)?,
    })
}

const RUN_COLUMNS: &str = "id, agent_id, kind, status, title, routine_id, opencode_session_id, prompt_preview, result_preview, error, created_at, started_at, finished_at";

fn run_from_row(r: &rusqlite::Row) -> rusqlite::Result<Run> {
    Ok(Run {
        id: r.get(0)?,
        agent_id: r.get(1)?,
        kind: r.get(2)?,
        status: r.get(3)?,
        title: r.get(4)?,
        routine_id: r.get(5)?,
        opencode_session_id: r.get(6)?,
        prompt_preview: r.get(7)?,
        result_preview: r.get(8)?,
        error: r.get(9)?,
        created_at: r.get(10)?,
        started_at: r.get(11)?,
        finished_at: r.get(12)?,
    })
}

/// Schema v2: durable runs + run events, indexes, and additive columns.
/// Idempotent and data-preserving: safe to run against v1 databases and
/// fresh ones alike. Stamped via PRAGMA user_version = 2.
fn migrate_v2(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS runs (
            id TEXT PRIMARY KEY,
            agent_id TEXT NOT NULL,
            kind TEXT NOT NULL,
            status TEXT NOT NULL,
            title TEXT NOT NULL,
            routine_id TEXT,
            opencode_session_id TEXT,
            prompt_preview TEXT NOT NULL DEFAULT '',
            result_preview TEXT NOT NULL DEFAULT '',
            error TEXT,
            created_at TEXT NOT NULL,
            started_at TEXT,
            finished_at TEXT,
            FOREIGN KEY(agent_id) REFERENCES agents(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS run_events (
            id TEXT PRIMARY KEY,
            run_id TEXT NOT NULL,
            seq INTEGER NOT NULL,
            kind TEXT NOT NULL,
            payload TEXT NOT NULL,
            created_at TEXT NOT NULL,
            FOREIGN KEY(run_id) REFERENCES runs(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_messages_agent_time ON messages(agent_id, created_at);
        CREATE INDEX IF NOT EXISTS idx_runs_agent_status ON runs(agent_id, status, created_at);
        CREATE INDEX IF NOT EXISTS idx_run_events_run_seq ON run_events(run_id, seq);
        CREATE INDEX IF NOT EXISTS idx_routines_due ON routines(enabled, next_run_at);
        CREATE INDEX IF NOT EXISTS idx_tasks_bucket ON tasks(bucket, updated_at);
        CREATE INDEX IF NOT EXISTS idx_approvals_status_time ON approvals(status, created_at);
        CREATE INDEX IF NOT EXISTS idx_audit_time ON audit_logs(created_at);
        CREATE INDEX IF NOT EXISTS idx_goals_agent_status ON goals(agent_id, status);
        ",
    )?;
    add_column_if_missing(conn, "agents", "model", "TEXT")?;
    add_column_if_missing(
        conn,
        "routines",
        "schedule_kind",
        "TEXT NOT NULL DEFAULT 'interval'",
    )?;
    add_column_if_missing(conn, "routines", "schedule_time", "TEXT")?;
    add_column_if_missing(conn, "routines", "timezone", "TEXT")?;
    add_column_if_missing(conn, "routines", "attempts", "INTEGER NOT NULL DEFAULT 0")?;
    add_column_if_missing(conn, "routines", "last_error", "TEXT")?;
    conn.execute_batch("PRAGMA user_version = 2;")?;
    Ok(())
}

fn add_column_if_missing(conn: &Connection, table: &str, column: &str, decl: &str) -> Result<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let cols: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if !cols.iter().any(|c| c == column) {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_database_migrates_preserving_rows() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("old.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE agents (
                    id TEXT PRIMARY KEY, name TEXT NOT NULL, role TEXT NOT NULL,
                    avatar_emoji TEXT NOT NULL, avatar_color TEXT NOT NULL,
                    system_prompt TEXT NOT NULL, workspace_path TEXT NOT NULL,
                    opencode_session_id TEXT, status TEXT NOT NULL,
                    unread_count INTEGER NOT NULL DEFAULT 0,
                    last_message_preview TEXT NOT NULL DEFAULT '',
                    last_active_at TEXT NOT NULL, created_at TEXT NOT NULL);
                 INSERT INTO agents VALUES
                    ('a1','A','R','x','#000','p','.','sess-1','idle',0,'',
                     '2026-01-01T00:00:00+00:00','2026-01-01T00:00:00+00:00');",
            )
            .unwrap();
        }
        let db = Database::open(&path).unwrap();
        let agents = db.list_agents().unwrap();
        assert_eq!(agents.len(), 1, "existing row preserved, no reseeding");
        assert_eq!(agents[0].opencode_session_id.as_deref(), Some("sess-1"));
        assert_eq!(agents[0].model, None);
        let v: i64 = db
            .conn
            .lock()
            .unwrap()
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 2);
        let run = db.create_run("a1", "chat", "t", None, "prev").unwrap();
        assert_eq!(run.status, "queued");
        let ev = db
            .append_run_event(&run.id, "text", &serde_json::json!({"delta": "hi"}))
            .unwrap();
        assert_eq!(ev.seq, 1);
        let ev2 = db
            .append_run_event(&run.id, "text", &serde_json::json!({"delta": "yo"}))
            .unwrap();
        assert_eq!(ev2.seq, 2);
    }
}
