pub mod db;
pub mod memory;
pub mod models;
pub mod opencode;
pub mod scheduler;

use anyhow::{anyhow, Result};
use db::Database;
use memory::MemoryStore;
use models::*;
use opencode::OpenCodeClient;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};

#[derive(Clone)]
pub struct OpenBudEngine {
    pub db: Database,
    pub memory: MemoryStore,
    pub opencode: OpenCodeClient,
    pub events: broadcast::Sender<ServerEvent>,
    status: Arc<RwLock<RuntimeStatus>>,
    opencode_port: u16,
}

impl OpenBudEngine {
    pub async fn init(
        data_dir: PathBuf,
        workspace_dir: PathBuf,
        opencode_port: u16,
    ) -> Result<Self> {
        Self::init_inner(data_dir, workspace_dir, opencode_port, true).await
    }

    async fn init_inner(
        data_dir: PathBuf,
        workspace_dir: PathBuf,
        opencode_port: u16,
        allow_spawn: bool,
    ) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let db = Database::open(&data_dir.join("openbud.db"))?;
        let memory = MemoryStore::new(data_dir.join("memory"))?;
        let opencode_url = format!("http://127.0.0.1:{}", opencode_port);
        let mut opencode = OpenCodeClient::new(opencode_url.clone(), allow_spawn);
        opencode.set_log_path(data_dir.join("opencode.log"));
        let (events, _) = broadcast::channel(256);

        let paused = db.is_kill_switch_paused().unwrap_or(false);
        let workspace_str = workspace_dir.to_string_lossy().to_string();

        let status = RuntimeStatus {
            opencode_connected: false,
            opencode_url,
            opencode_version: None,
            last_error: None,
            kill_switch_paused: paused,
            workspace_dir: workspace_str,
        };

        let engine = Self {
            db,
            memory,
            opencode,
            events,
            status: Arc::new(RwLock::new(status)),
            opencode_port,
        };

        engine.refresh_runtime_status().await;
        Ok(engine)
    }

    /// Kill the supervised OpenCode process. Callers (server main, Tauri quit
    /// handler) must invoke this on every exit path.
    pub fn shutdown(&self) {
        self.opencode.shutdown();
    }

    pub async fn refresh_runtime_status(&self) -> RuntimeStatus {
        let workspace_dir = {
            let st = self.status.read().await;
            st.workspace_dir.clone()
        };
        let (connected, err) = self
            .opencode
            .ensure_running(self.opencode_port, &workspace_dir)
            .await;
        let paused = self.db.is_kill_switch_paused().unwrap_or(false);

        let updated = {
            let mut st = self.status.write().await;
            st.opencode_connected = connected;
            st.last_error = err;
            st.kill_switch_paused = paused;
            st.clone()
        };
        let _ = self
            .events
            .send(ServerEvent::RuntimeStatusChanged(updated.clone()));
        updated
    }

    pub async fn runtime_status(&self) -> RuntimeStatus {
        self.status.read().await.clone()
    }

    pub async fn set_kill_switch(&self, paused: bool) -> Result<RuntimeStatus> {
        self.db.set_kill_switch_paused(paused)?;
        let summary = if paused {
            "Kill switch activated — all scheduled routines paused"
        } else {
            "Kill switch released — scheduled routines resumed"
        };
        let audit = self.db.add_audit(None, "kill_switch", summary, None)?;
        let _ = self.events.send(ServerEvent::AuditLogged(audit));

        let updated = {
            let mut st = self.status.write().await;
            st.kill_switch_paused = paused;
            st.clone()
        };
        let _ = self
            .events
            .send(ServerEvent::RuntimeStatusChanged(updated.clone()));
        Ok(updated)
    }

    pub async fn send_message(&self, agent_id: &str, req: SendMessageRequest) -> Result<Message> {
        let agent = self
            .db
            .get_agent(agent_id)?
            .ok_or_else(|| anyhow!("Agent not found: {}", agent_id))?;

        let user_msg = self
            .db
            .add_message(agent_id, "user", &req.content, None, None)?;
        let _ = self.events.send(ServerEvent::MessageCreated(user_msg));

        if let Some(updated_agent) = self.db.update_agent_runtime(
            agent_id,
            "working",
            None,
            Some(&truncate_preview(&req.content)),
            0,
        )? {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }

        // Compose context with system prompt + file-backed memory
        let memory_context = self.memory.context_snippet();
        let full_prompt = format!(
            "{}\n\n[Persistent Memory Context]\n{}\n\n[User Message]\n{}",
            agent.system_prompt, memory_context, req.content
        );

        let (reply_text, session_id) = match self.invoke_agent_runtime(&agent, &full_prompt).await {
            Ok(v) => v,
            Err(e) => {
                // Truthful failure: never fabricate an assistant reply. Record a
                // system error card + audit, reset agent state, propagate the error.
                let err_text =
                    format!("⚠ This turn failed and was not executed by the agent.\n\n{e}");
                if let Ok(err_msg) =
                    self.db
                        .add_message(agent_id, "system", &err_text, Some("error"), None)
                {
                    let _ = self.events.send(ServerEvent::MessageCreated(err_msg));
                }
                if let Some(updated_agent) = self
                    .db
                    .update_agent_runtime(agent_id, "idle", None, None, 0)
                    .ok()
                    .flatten()
                {
                    let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
                }
                if let Ok(audit) = self.db.add_audit(
                    Some(agent_id),
                    "turn_failed",
                    &format!("{} turn failed", agent.name),
                    Some(&truncate_preview(&e.to_string())),
                ) {
                    let _ = self.events.send(ServerEvent::AuditLogged(audit));
                }
                return Err(e);
            }
        };

        let assistant_msg = self
            .db
            .add_message(agent_id, "assistant", &reply_text, None, None)?;
        let _ = self
            .events
            .send(ServerEvent::MessageCreated(assistant_msg.clone()));

        if let Some(updated_agent) = self.db.update_agent_runtime(
            agent_id,
            "idle",
            session_id.as_deref(),
            Some(&truncate_preview(&reply_text)),
            0,
        )? {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }

        let audit = self.db.add_audit(
            Some(agent_id),
            "message_turn",
            &format!("{} replied to user prompt", agent.name),
            Some(&truncate_preview(&req.content)),
        )?;
        let _ = self.events.send(ServerEvent::AuditLogged(audit));

        Ok(assistant_msg)
    }

    async fn invoke_agent_runtime(
        &self,
        agent: &Agent,
        full_prompt: &str,
    ) -> Result<(String, Option<String>)> {
        let workspace_dir = self.status.read().await.workspace_dir.clone();
        let (connected, err) = self
            .opencode
            .ensure_running(self.opencode_port, &workspace_dir)
            .await;
        if !connected {
            return Err(anyhow!(
                "OpenCode runtime unreachable at {}: {}. The turn was NOT executed — check that OpenCode is installed and authenticated, then retry.",
                self.opencode.base_url(),
                err.unwrap_or_else(|| "no error detail".to_string())
            ));
        }

        let mut session_id = agent.opencode_session_id.clone();
        if session_id.is_none() {
            let new_id = self
                .opencode
                .create_session(&format!("OpenBud · {}", agent.name))
                .await
                .map_err(|e| anyhow!("Failed to create OpenCode session: {e}"))?;
            session_id = Some(new_id);
        }
        let sid = session_id
            .clone()
            .ok_or_else(|| anyhow!("OpenCode session id missing after creation"))?;
        let text = self
            .opencode
            .send_prompt(&sid, full_prompt)
            .await
            .map_err(|e| anyhow!("OpenCode prompt failed: {e}"))?;
        Ok((text, session_id))
    }

    pub async fn run_routine_now(&self, routine_id: &str) -> Result<Routine> {
        let routine = self
            .db
            .get_routine(routine_id)?
            .ok_or_else(|| anyhow!("Routine not found: {}", routine_id))?;

        if self.db.is_kill_switch_paused().unwrap_or(false) {
            return Err(anyhow!(
                "Kill switch is active; resume OpenBud before running routines."
            ));
        }

        let agent = self
            .db
            .get_agent(&routine.agent_id)?
            .ok_or_else(|| anyhow!("Agent not found for routine"))?;

        if let Some(updated_agent) = self
            .db
            .update_agent_runtime(&agent.id, "working", None, None, 0)?
        {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }

        let prompt = format!(
            "{}\n\n[Scheduled Routine: {}]\n{}",
            agent.system_prompt, routine.title, routine.prompt
        );
        let (reply, session_id) = match self.invoke_agent_runtime(&agent, &prompt).await {
            Ok(v) => v,
            Err(e) => {
                // Truthful failure: surface a needs-input task + audit, advance the
                // schedule once (retry policy arrives with scheduler v2), propagate.
                let task = self.db.upsert_task(
                    &agent.id,
                    &routine.title,
                    &format!("Failed · {}", truncate_preview(&e.to_string())),
                    "needs_input",
                )?;
                let _ = self.events.send(ServerEvent::TaskUpdated(task));
                let updated_routine = self
                    .db
                    .mark_routine_ran(&routine.id, routine.interval_seconds)?
                    .unwrap_or_else(|| routine.clone());
                let _ = self
                    .events
                    .send(ServerEvent::RoutineUpdated(updated_routine));
                if let Some(updated_agent) = self
                    .db
                    .update_agent_runtime(&agent.id, "idle", None, None, 1)?
                {
                    let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
                }
                let audit = self.db.add_audit(
                    Some(&agent.id),
                    "routine_failed",
                    &format!("Routine '{}' failed", routine.title),
                    Some(&truncate_preview(&e.to_string())),
                )?;
                let _ = self.events.send(ServerEvent::AuditLogged(audit));
                return Err(e);
            }
        };

        let card = serde_json::json!({
            "title": format!("Routine: {}", routine.title),
            "schedule": routine.schedule_label,
            "items": [truncate_preview(&reply)]
        });
        let msg =
            self.db
                .add_message(&agent.id, "assistant", &reply, Some("routine"), Some(card))?;
        let _ = self.events.send(ServerEvent::MessageCreated(msg));

        let task = self.db.upsert_task(
            &agent.id,
            &routine.title,
            &format!("Ready for review · {}", routine.schedule_label),
            "ready_for_review",
        )?;
        let _ = self.events.send(ServerEvent::TaskUpdated(task));

        let updated_routine = self
            .db
            .mark_routine_ran(&routine.id, routine.interval_seconds)?
            .unwrap_or(routine);
        let _ = self
            .events
            .send(ServerEvent::RoutineUpdated(updated_routine.clone()));

        if let Some(updated_agent) = self.db.update_agent_runtime(
            &agent.id,
            "idle",
            session_id.as_deref(),
            Some(&truncate_preview(&reply)),
            1,
        )? {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }

        let audit = self.db.add_audit(
            Some(&agent.id),
            "routine_run",
            &format!("Executed routine '{}'", updated_routine.title),
            None,
        )?;
        let _ = self.events.send(ServerEvent::AuditLogged(audit));

        Ok(updated_routine)
    }

    pub async fn resolve_approval(&self, id: &str, approved: bool) -> Result<ApprovalRequest> {
        let status = if approved { "approved" } else { "denied" };
        let req = self
            .db
            .resolve_approval(id, status)?
            .ok_or_else(|| anyhow!("Approval request not found: {}", id))?;
        let _ = self.events.send(ServerEvent::ApprovalUpdated(req.clone()));

        let reply = if approved {
            format!("Approved **{}**. Proceeding now.", req.title)
        } else {
            format!("Understood — skipped **{}**.", req.title)
        };
        let msg = self
            .db
            .add_message(&req.agent_id, "assistant", &reply, None, None)?;
        let _ = self.events.send(ServerEvent::MessageCreated(msg));

        if let Some(updated_agent) =
            self.db
                .update_agent_runtime(&req.agent_id, "idle", None, Some(&reply), 0)?
        {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }

        let audit = self.db.add_audit(
            Some(&req.agent_id),
            "approval_decision",
            &format!("User {} '{}'", status, req.title),
            None,
        )?;
        let _ = self.events.send(ServerEvent::AuditLogged(audit));

        Ok(req)
    }

    pub async fn trigger_dream(&self) -> Result<MemoryFile> {
        let recent = self.db.recent_messages_all(20)?;
        let file = self.memory.dream(&recent)?;
        let audit = self.db.add_audit(
            None,
            "memory_dream",
            "Completed background memory dreaming consolidation",
            Some("Updated learnings.md"),
        )?;
        let _ = self.events.send(ServerEvent::AuditLogged(audit));
        Ok(file)
    }
}

fn truncate_preview(s: &str) -> String {
    let first_line = s.lines().next().unwrap_or("").trim();
    let mut out: String = first_line.chars().take(90).collect();
    if first_line.chars().count() > 90 {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn engine_initializes_and_dreams() {
        let tmp = TempDir::new().unwrap();
        // Hermetic: spawn disabled + dead port, so no real OpenCode process is started.
        let engine = OpenBudEngine::init_inner(
            tmp.path().join("data"),
            tmp.path().to_path_buf(),
            49999,
            false,
        )
        .await
        .unwrap();

        let agents = engine.db.list_agents().unwrap();
        assert_eq!(agents.len(), 4);

        let files = engine.memory.list().unwrap();
        assert_eq!(files.len(), 4);

        let dreamed = engine.trigger_dream().await.unwrap();
        assert!(dreamed.content.contains("Dreaming Pass"));
    }
}
