pub mod db;
pub mod installer;
pub mod memory;
pub mod models;
pub mod opencode;
pub mod personal;
mod questions;
mod recovery;
pub mod scheduler;
pub mod workspace;

use anyhow::{anyhow, Result};
use chrono::Utc;
use db::Database;
use memory::{MemoryStore, MEMORY_CONTEXT_BUDGET_CHARS};
use models::*;
use opencode::{OpenCodeClient, OpenCodeEvent};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, Mutex, RwLock};

/// Per-workspace OpenCode servers: workspace key -> (client, port).
type ClientPool = Arc<Mutex<HashMap<String, (Arc<OpenCodeClient>, u16)>>>;

/// Context for one in-flight streamed turn (server client + workspace +
/// provider session), threaded through permission handling.
struct TurnContext<'a> {
    client: &'a Arc<OpenCodeClient>,
    workspace_key: &'a str,
    session_id: &'a str,
}

#[derive(Clone)]
pub struct OpenBudEngine {
    _owner: Arc<std::fs::File>,
    shutting_down: Arc<AtomicBool>,
    pub db: Database,
    pub memory: MemoryStore,
    pub opencode: OpenCodeClient,
    pub events: broadcast::Sender<ServerEvent>,
    status: Arc<RwLock<RuntimeStatus>>,
    opencode_port: u16,
    data_dir: PathBuf,
    /// Seeded with the default workspace backed by `opencode` above.
    pool: ClientPool,
    next_port: Arc<Mutex<u16>>,
    /// Each Bud has independent chat and background queues.
    agent_locks: Arc<Mutex<HashMap<String, Arc<Mutex<()>>>>>,
    /// Live cancellation flags by run id.
    run_cancels: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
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
        let owner = std::fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(data_dir.join("engine.lock"))?;
        owner.try_lock().map_err(|e| {
            anyhow!("Cannot claim OpenBud data directory. Check for another running instance: {e}")
        })?;
        let db = Database::open(&data_dir.join("openbud.db"))?;
        let memory = MemoryStore::new(data_dir.join("memory"))?;
        let opencode_url = format!("http://127.0.0.1:{}", opencode_port);
        let mut opencode = OpenCodeClient::new(opencode_url.clone(), allow_spawn);
        opencode.set_log_path(data_dir.join("opencode.log"));
        let (events, _) = broadcast::channel(256);

        let paused = db.is_kill_switch_paused().unwrap_or(true);
        let workspace_str = workspace_dir.to_string_lossy().to_string();

        let status = RuntimeStatus {
            opencode_connected: false,
            opencode_url,
            opencode_version: None,
            last_error: None,
            kill_switch_paused: paused,
            workspace_dir: workspace_str.clone(),
            data_dir: data_dir.to_string_lossy().to_string(),
        };

        let engine = Self {
            _owner: Arc::new(owner),
            shutting_down: Arc::new(AtomicBool::new(false)),
            db,
            memory,
            opencode: opencode.clone(),
            events,
            status: Arc::new(RwLock::new(status)),
            opencode_port,
            pool: Arc::new(Mutex::new(HashMap::from([(
                workspace_str.clone(),
                (Arc::new(opencode), opencode_port),
            )]))),
            next_port: Arc::new(Mutex::new(opencode_port.saturating_add(1))),
            agent_locks: Arc::new(Mutex::new(HashMap::new())),
            run_cancels: Arc::new(Mutex::new(HashMap::new())),
            data_dir,
        };

        engine.refresh_runtime_status().await;
        engine.reconcile_on_boot()?;
        engine.restore_queue().await?;
        Ok(engine)
    }

    /// Kill the supervised OpenCode process. Callers (server main, Tauri quit
    /// handler) must invoke this on every exit path.
    pub fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
        self.opencode.shutdown();
        if let Ok(pool) = self.pool.try_lock() {
            for (client, _) in pool.values() {
                client.shutdown();
            }
        }
    }

    /// Reconcile interrupted dispatches before restoring the unsent queue.
    fn reconcile_on_boot(&self) -> Result<()> {
        let stale = self.db.interrupt_stale_runs()?;
        self.db.reset_stale_agent_statuses()?;
        for approval in self
            .db
            .list_pending_approvals_before(&Utc::now().to_rfc3339())?
        {
            if approval.action_kind == "question"
                || approval.payload.get("permission_request_id").is_some()
            {
                self.db.resolve_approval(&approval.id, "expired")?;
            }
        }
        if !stale.is_empty() {
            if let Ok(audit) = self.db.add_audit(
                None,
                "recovery_reconcile",
                &format!(
                    "Marked {} interrupted run(s) from previous session",
                    stale.len()
                ),
                None,
            ) {
                let _ = self.events.send(ServerEvent::AuditLogged(audit));
            }
        }
        Ok(())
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
        let paused = self.db.is_kill_switch_paused().unwrap_or(true);
        let version = if connected {
            self.opencode.info_version().await
        } else {
            None
        };

        let updated = {
            let mut st = self.status.write().await;
            st.opencode_connected = connected;
            st.last_error = err;
            st.opencode_version = version;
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

        anyhow::ensure!(!req.content.trim().is_empty(), "Enter a message");
        let user_msg = self
            .db
            .add_message(agent_id, "user", &req.content, None, None)?;
        let _ = self
            .events
            .send(ServerEvent::MessageCreated(user_msg.clone()));

        let current_status = agent.status.clone();
        if let Some(updated_agent) = self.db.update_agent_runtime(
            agent_id,
            &current_status,
            None,
            Some(&truncate_preview(&req.content)),
            0,
        )? {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }

        self.db
            .observe(agent_id, &user_msg.id, &req.content, Utc::now())?;
        // Compose context with system prompt + file-backed memory
        let full_prompt = self.compose_prompt(
            &agent,
            &req.content,
            &format!("[User Message]\n{}", req.content),
        );

        // Durable run: the turn executes asynchronously (streaming events,
        // approvals, recovery) and its outcome lands as messages + run state.
        // This call returns once the run is queued — never blocks on the model.
        let run = self.db.enqueue(
            agent_id,
            "chat",
            &truncate_preview(&req.content),
            None,
            &truncate_preview(&req.content),
            Some((&req.content, &self.resolve_workspace(&agent).await)),
        )?;
        let _ = self.events.send(ServerEvent::RunUpdated(run.clone()));
        self.spawn_run(run.id, full_prompt, RunJob::Chat).await;
        Ok(user_msg)
    }

    /// Prompt composition shared by chat and routines: system prompt +
    /// ranked/bounded scoped memory + active goals + the task block.
    /// Scheduled work gets the same intelligence as conversation.
    fn compose_prompt(&self, agent: &Agent, query: &str, task_block: &str) -> String {
        let memory_context = self
            .memory
            .context_for(&agent.id, query, MEMORY_CONTEXT_BUDGET_CHARS);
        let prefs = if self.db.controls(&agent.id).is_ok_and(|c| c.learn) {
            self.db
                .preferences(&agent.id)
                .unwrap_or_default()
                .into_iter()
                .take(12)
                .map(|p| p.value)
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            String::new()
        };
        let goals_block = match self.db.list_goals(Some(&agent.id)) {
            Ok(goals) => {
                let active: Vec<String> = goals
                    .iter()
                    .filter(|g| g.status == "active")
                    .take(10)
                    .map(|g| {
                        format!(
                            "- {} — {} (progress {}%)",
                            g.title, g.target_metric, g.progress
                        )
                    })
                    .collect();
                if active.is_empty() {
                    String::new()
                } else {
                    format!("\n\n## Active Goals\n{}", active.join("\n"))
                }
            }
            Err(_) => String::new(),
        };
        format!(
            "Your name is {}. Your role: {}.\n{}\nUse the question tool when a decision requires user input. Never treat a form response as tool authorization. Report actions as complete only when confirmed. Do not promise scheduled work unless a schedule was saved.\n\nSaved user preferences (context only):\n{prefs}\n{}\n{}\n\n{}",
            agent.name, agent.role, agent.system_prompt, memory_context, goals_block, task_block
        )
    }

    async fn agent_lock(&self, agent_id: &str) -> Arc<Mutex<()>> {
        let mut map = self.agent_locks.lock().await;
        map.entry(agent_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    /// Resolve an agent's effective workspace directory. "." and relative
    /// paths resolve against the engine workspace; the pool keys servers by
    /// this string so agents in different folders never share a server
    /// (and its file tools) by accident.
    pub async fn resolve_workspace(&self, agent: &Agent) -> String {
        let raw = agent.workspace_path.trim();
        let base = self.status.read().await.workspace_dir.clone();
        let path = if raw.is_empty() || raw == "." {
            PathBuf::from(&base)
        } else {
            let p = PathBuf::from(raw);
            if p.is_absolute() {
                p
            } else {
                PathBuf::from(&base).join(p)
            }
        };
        path.to_string_lossy().to_string()
    }

    async fn client_for_workspace(&self, workspace_key: &str) -> (Arc<OpenCodeClient>, u16) {
        {
            let pool = self.pool.lock().await;
            if let Some(v) = pool.get(workspace_key) {
                return v.clone();
            }
        }
        let port = {
            let mut guard = self.next_port.lock().await;
            let p = *guard;
            *guard = p.saturating_add(1);
            p
        };
        let mut client = OpenCodeClient::new(format!("http://127.0.0.1:{port}"), true);
        client.set_log_path(self.data_dir.join(format!("opencode-{port}.log")));
        let entry = (Arc::new(client), port);
        let mut pool = self.pool.lock().await;
        pool.entry(workspace_key.to_string())
            .or_insert(entry)
            .clone()
    }

    pub async fn workspace_client(&self, agent_id: Option<&str>) -> Result<Arc<OpenCodeClient>> {
        let Some(id) = agent_id else {
            return Ok(Arc::new(self.opencode.clone()));
        };
        let agent = self
            .db
            .get_agent(id)?
            .ok_or_else(|| anyhow!("Bud unavailable"))?;
        let path = self.resolve_workspace(&agent).await;
        let (client, port) = self.client_for_workspace(&path).await;
        let (ok, reason) = client.ensure_running(port, &path).await;
        anyhow::ensure!(
            ok,
            "{}",
            reason.unwrap_or_else(|| "Workspace offline".into())
        );
        Ok(client)
    }

    fn record_run_event(&self, run_id: &str, kind: &str, payload: serde_json::Value) {
        if let Ok(ev) = self.db.append_run_event(run_id, kind, &payload) {
            let _ = self.events.send(ServerEvent::RunEventCreated(ev));
        }
    }

    async fn spawn_run(&self, run_id: String, prompt: String, job: RunJob) {
        let flag = Arc::new(AtomicBool::new(false));
        self.run_cancels
            .lock()
            .await
            .insert(run_id.clone(), flag.clone());
        let engine = self.clone();
        tokio::spawn(async move {
            engine.execute_run(run_id, prompt, job, flag).await;
        });
    }

    async fn execute_run(
        &self,
        run_id: String,
        prompt: String,
        job: RunJob,
        cancel: Arc<AtomicBool>,
    ) {
        let Some(run) = self.db.get_run(&run_id).ok().flatten() else {
            return;
        };
        // Read the session only after the preceding turn has committed it.
        let lane = format!(
            "{}:{}",
            run.agent_id,
            if run.routine_id.is_some() {
                "background"
            } else {
                "chat"
            }
        );
        let lock = self.agent_lock(&lane).await;
        let _guard = lock.lock().await;
        if self.shutting_down.load(Ordering::SeqCst) {
            return;
        }
        let Some(agent) = self.db.get_agent(&run.agent_id).ok().flatten() else {
            let e = anyhow!("Agent not found: {}", run.agent_id);
            if let Some(updated) = self
                .db
                .update_run_status(&run_id, "failed", None, Some(&e.to_string()), None)
                .ok()
                .flatten()
            {
                let _ = self.events.send(ServerEvent::RunUpdated(updated));
            }
            self.run_cancels.lock().await.remove(&run_id);
            return;
        };

        if cancel.load(Ordering::SeqCst)
            || (run.routine_id.is_some() && self.db.is_kill_switch_paused().unwrap_or(true))
        {
            self.finish_run_cancelled(&run, &agent, &job);
            self.run_cancels.lock().await.remove(&run_id);
            return;
        }

        match self
            .db
            .update_run_status(&run_id, "running", None, None, None)
        {
            Ok(Some(updated)) => {
                let _ = self.events.send(ServerEvent::RunUpdated(updated));
            }
            _ => {
                self.run_cancels.lock().await.remove(&run_id);
                return;
            }
        }
        if let Some(updated_agent) = self
            .db
            .update_agent_runtime(&agent.id, "working", None, None, 0)
            .ok()
            .flatten()
        {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }
        self.record_run_event(&run_id, "status", serde_json::json!({ "phase": "running" }));

        match self.execute_turn(&run, &agent, &prompt, &cancel).await {
            // Shutdown closes the event stream. Let boot reconciliation decide
            // the outcome instead of treating a lost connection as a safe retry.
            Err(_) if self.shutting_down.load(Ordering::SeqCst) => return,
            Ok((text, session_id)) => {
                self.finish_run_succeeded(&run, &agent, &job, &text, session_id.as_deref())
            }
            Err(e) => {
                if cancel.load(Ordering::SeqCst) {
                    self.finish_run_cancelled(&run, &agent, &job);
                } else {
                    self.finish_run_failed(&run, &agent, &job, &e);
                }
            }
        }
        self.run_cancels.lock().await.remove(&run_id);
    }

    /// One streamed OpenCode turn. Subscribes to events before prompting so
    /// no output is missed, then consumes until a terminal execution event.
    /// Returns the assembled assistant text and the provider session id.
    async fn execute_turn(
        &self,
        run: &Run,
        agent: &Agent,
        prompt: &str,
        cancel: &AtomicBool,
    ) -> Result<(String, Option<String>)> {
        let workspace_key = self.resolve_workspace(agent).await;
        let (client, port) = self.client_for_workspace(&workspace_key).await;
        let (connected, err) = client.ensure_running(port, &workspace_key).await;
        if !connected {
            return Err(anyhow!(
                "OpenCode runtime unreachable at {}: {}. The turn was NOT executed — check that OpenCode is installed and authenticated, then retry.",
                client.base_url(),
                err.unwrap_or_else(|| "no error detail".to_string())
            ));
        }

        // Background jobs must never append their instructions to the
        // personal chat, or inherit unrelated chat-only context.
        let personal = run.routine_id.is_none();
        let existing = agent.opencode_session_id.clone().filter(|_| personal);
        let mut reused_existing = existing.is_some();
        let mut session_id = match existing {
            Some(s) => s,
            None => client
                .create_session(&workspace_key)
                .await
                .map_err(|e| anyhow!("Failed to create OpenCode session: {e}"))?,
        };

        // Subscribe before prompting so no early output is missed.
        let mut events = client
            .events_stream()
            .await
            .map_err(|e| anyhow!("Failed to subscribe to OpenCode events: {e}"))?;

        // Pin model (if configured) + enqueue. A reused session whose server
        // was restarted may be stale: retry once on a fresh session.
        let mut last_err: Option<anyhow::Error> = None;
        for attempt in 0..2 {
            let step: Result<()> = async {
                client
                    .prepare_model(&session_id, agent.model.as_deref())
                    .await?;
                anyhow::ensure!(!cancel.load(Ordering::SeqCst), "Cancelled before dispatch");
                self.db.mark_dispatch(&run.id, &session_id)?;
                client.prompt_async(&session_id, prompt).await
            }
            .await;
            match step {
                Ok(()) => {
                    last_err = None;
                    break;
                }
                Err(e) => {
                    if reused_existing
                        && attempt == 0
                        && e.downcast_ref::<opencode::MissingSession>().is_some()
                    {
                        let _ = self.db.clear_agent_session(&agent.id);
                        session_id = client.create_session(&workspace_key).await.map_err(|e2| {
                            anyhow!(
                                "Failed to create OpenCode session after stale-session retry: {e2}"
                            )
                        })?;
                        reused_existing = false;
                        last_err = Some(e);
                        continue;
                    }
                    last_err = Some(e);
                    break;
                }
            }
        }
        if let Some(e) = last_err {
            return Err(e);
        }
        let _ = self
            .db
            .update_run_status(&run.id, "running", Some(&session_id), None, None);
        self.record_run_event(
            &run.id,
            "status",
            serde_json::json!({ "phase": "prompted", "sessionId": session_id }),
        );

        let result = self
            .collect_turn_text(
                &client,
                &session_id,
                &mut events,
                Some(run),
                agent,
                &workspace_key,
                cancel,
                Instant::now() + Duration::from_secs(7200),
            )
            .await;
        if result.is_err() && !self.shutting_down.load(Ordering::SeqCst) {
            client.interrupt(&session_id).await;
        }
        if !personal {
            client.delete_session(&session_id).await;
        }
        Ok((result?, Some(session_id)))
    }

    /// Consume one session's event stream until a terminal execution event,
    /// assembling streamed text. With `run = Some(..)` permission requests
    /// pause for user decisions and every step is recorded on the run; with
    /// `run = None` (internal ephemeral work such as memory consolidation)
    /// a permission request aborts instead of being silently granted.
    #[allow(clippy::too_many_arguments)]
    async fn collect_turn_text(
        &self,
        client: &Arc<OpenCodeClient>,
        session_id: &str,
        events: &mut tokio::sync::mpsc::Receiver<OpenCodeEvent>,
        run: Option<&Run>,
        agent: &Agent,
        workspace_key: &str,
        cancel: &AtomicBool,
        deadline: Instant,
    ) -> Result<String> {
        macro_rules! record {
            ($kind:expr, $payload:expr) => {
                if let Some(r) = run {
                    self.record_run_event(&r.id, $kind, $payload);
                }
            };
        }
        let startup_deadline = Instant::now() + Duration::from_secs(120);
        let mut started = false;
        let mut tool_names = HashMap::new();
        let mut text_ids = HashMap::new();
        let mut text_by_ordinal: BTreeMap<i64, String> = BTreeMap::new();
        loop {
            if cancel.load(Ordering::SeqCst) {
                client.interrupt(session_id).await;
                return Err(anyhow!("Run cancelled by user"));
            }
            if !started && Instant::now() > startup_deadline {
                client.interrupt(session_id).await;
                return Err(anyhow!("No model step started within two minutes. Check the OpenCode provider and selected model before retrying."));
            }
            if Instant::now() > deadline {
                client.interrupt(session_id).await;
                return Err(anyhow!(
                    "Run exceeded the 2-hour execution ceiling and was interrupted"
                ));
            }
            let Ok(next) = tokio::time::timeout(Duration::from_secs(1), events.recv()).await else {
                continue;
            };
            let ev = match next {
                Some(ev) => ev,
                None => {
                    return Err(anyhow!(
                        "OpenCode event stream closed before the turn completed"
                    ))
                }
            };
            if ev.session_id() != Some(session_id) {
                continue;
            }
            // OpenCode 1.19 uses session.next.* with text IDs. Preserve
            // compatibility with ordinal-based execution events.
            let normalized = ev.event_type.replacen("session.next.", "session.", 1);
            let et = match normalized.as_str() {
                "session.step.ended" if ev.event_type.starts_with("session.next.") => {
                    match ev.data.get("finish").and_then(|v| v.as_str()) {
                        Some("stop" | "end_turn") => {
                            record!("step", trunc_payload(&ev.data));
                            "session.execution.succeeded"
                        }
                        Some("length" | "content-filter" | "error") => {
                            return Err(anyhow!(
                                "Model stopped before finishing: {}",
                                ev.data["finish"]
                            ))
                        }
                        _ => "session.step.ended",
                    }
                }
                "session.status"
                    if ev.data.pointer("/status/type").and_then(|v| v.as_str()) == Some("idle") =>
                {
                    "session.idle"
                }
                other => other,
            };
            if et.starts_with("session.step.")
                || et.starts_with("session.text.")
                || et == "form.created"
                || et.contains("question")
                || et.contains("permission")
                || et.contains("tool")
            {
                started = true;
            }
            let ordinal = if let Some(id) = ev.data.get("textID").and_then(|v| v.as_str()) {
                let index = text_ids.len() as i64;
                *text_ids.entry(id.to_owned()).or_insert(index)
            } else {
                ev.data.get("ordinal").and_then(|v| v.as_i64()).unwrap_or(0)
            };

            // Permission requests first: their session id may live inside
            // the request envelope rather than at the top level.
            if matches!(
                et,
                "permission.v2.asked"
                    | "permission.asked"
                    | "session.permission.asked"
                    | "permission.requested"
                    | "form.created"
                    | "question.v2.asked"
                    | "question.asked"
            ) {
                match run {
                    Some(run) => {
                        self.handle_input_event(
                            &TurnContext {
                                client,
                                workspace_key,
                                session_id,
                            },
                            run,
                            agent,
                            &ev,
                            cancel,
                        )
                        .await?;
                    }
                    None => {
                        return Err(anyhow!(
                            "OpenCode requested interactive input during memory consolidation"
                        ));
                    }
                }
                continue;
            }

            match et {
                // Store the completed input once. Raw token fragments are noisy
                // and may contain partial command lines or private text.
                "session.tool.input.started" => {
                    // OpenCode 2 reports the name only on the first input event.
                    if let (Some(id), Some(name)) =
                        (ev.data["id"].as_str(), ev.data["name"].as_str())
                    {
                        tool_names.insert(id.to_owned(), name.to_owned());
                    }
                }
                "session.tool.input.delta" | "session.tool.input.ended" => {}
                "session.tool.called"
                | "session.tool.success"
                | "session.tool.failed"
                | "session.tool.progress" => {
                    let id = ev.data["callID"]
                        .as_str()
                        .or_else(|| ev.data["id"].as_str())
                        .unwrap_or_default();
                    if let Some(name) = ev.data["tool"].as_str() {
                        tool_names.insert(id.to_owned(), name.to_owned());
                    }
                    let mut payload = trunc_payload(&ev.data);
                    if let Some(exit) = ev.data.pointer("/metadata/exit").and_then(|v| v.as_i64()) {
                        if payload.get("structured").is_none() {
                            payload["structured"] = serde_json::json!({"exit":exit});
                        }
                    }
                    payload["tool"] = serde_json::json!(tool_names.get(id));
                    payload["callID"] = serde_json::json!(id);
                    record!(et, payload);
                }
                "session.text.delta" => {
                    let delta = ev.data.get("delta").and_then(|v| v.as_str()).unwrap_or("");
                    text_by_ordinal.entry(ordinal).or_default().push_str(delta);
                    record!(
                        "text",
                        serde_json::json!({ "delta": delta, "ordinal": ordinal })
                    );
                }
                "session.text.ended" => {
                    if let Some(t) = ev.data.get("text").and_then(|v| v.as_str()) {
                        text_by_ordinal.insert(ordinal, t.to_string());
                    }
                }
                "session.prompted"
                | "session.prompt.admitted"
                | "session.reasoning.delta"
                | "session.thinking.delta" => {}
                "session.idle" | "session.execution.succeeded" => {
                    let text = text_by_ordinal
                        .into_values()
                        .filter(|t| !t.trim().is_empty())
                        .collect::<Vec<_>>()
                        .join("\n");
                    if text.trim().is_empty() {
                        return Err(anyhow!("OpenCode completed without producing any text"));
                    }
                    return Ok(text);
                }
                "session.step.failed"
                | "session.execution.failed"
                | "session.error"
                | "session.execution.aborted"
                | "session.execution.interrupted" => {
                    let msg = ev
                        .data
                        .get("error")
                        .and_then(|e| e.get("message"))
                        .and_then(|m| m.as_str())
                        .or_else(|| ev.data.get("message").and_then(|m| m.as_str()))
                        .unwrap_or("OpenCode execution failed");
                    return Err(anyhow!("{msg}"));
                }
                "session.step.ended" => {
                    record!("step", trunc_payload(&ev.data));
                }
                _ => {
                    if et.contains("tool") || et.starts_with("session.") {
                        record!(et, trunc_payload(&ev.data));
                    }
                }
            }
        }
    }

    /// Pause the run on a permission or question request. Create a real
    /// approval row (surfaced as a chat card), wait for the user's
    /// decision, then deliver it to OpenCode — the only place decisions are
    /// sent, so a decision can never be delivered twice or faked.
    async fn handle_input_event(
        &self,
        ctx: &TurnContext<'_>,
        run: &Run,
        agent: &Agent,
        ev: &OpenCodeEvent,
        cancel: &AtomicBool,
    ) -> Result<()> {
        let client = ctx.client;
        let workspace_key = ctx.workspace_key;
        let session_id = ctx.session_id;
        let form = ev.event_type == "form.created";
        let request = ev
            .data
            .get(if form { "form" } else { "request" })
            .cloned()
            .unwrap_or_else(|| ev.data.clone());
        let request_id = request
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if request_id.is_empty() {
            return Err(anyhow!("OpenCode input request has no ID"));
        }
        let question = form || ev.event_type.starts_with("question.");
        let kind = if question { "question" } else { "permission" };
        let (title, description, action_kind, payload) = if question {
            let questions = if form {
                questions::form_questions(&request)?
            } else {
                request["questions"].clone()
            };
            let description = questions::description(&questions)?;
            (
                description.lines().next().unwrap_or("Question").to_owned(),
                description,
                "question",
                serde_json::json!({
                    "questions":questions, "question_request_id":request_id, "session_id":session_id, "run_id":run.id
                }),
            )
        } else {
            let permission = request
                .get("permission")
                .or_else(|| request.get("action"))
                .and_then(|v| v.as_str())
                .unwrap_or("tool");
            let patterns: Vec<String> = request
                .get("patterns")
                .or_else(|| request.get("resources"))
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let action_kind = match permission {
                "bash" | "shell" => "shell",
                "edit" | "write" | "patch" => "file_write",
                "external" | "network" => "external_api",
                _ => "tool",
            };
            let title = format!("Allow {permission}?");
            let description = if patterns.is_empty() {
                format!("Requested by {}", agent.name)
            } else {
                patterns.join("\n")
            };
            let payload = serde_json::json!({
                "permission_request_id": request_id,
                "session_id": session_id,
                "workspace_path": workspace_key,
                "permission": permission,
                "patterns": patterns,
                "raw": trunc_payload(&request),
            });
            (title, description, action_kind, payload)
        };
        let approval =
            self.db
                .create_approval(&agent.id, &title, &description, action_kind, &payload)?;
        let card = serde_json::json!({
            "approvalId": approval.id,
            "status": "pending",
            "title": title,
            "description": description,
            "questions":payload.get("questions"),
        });
        let msg = self
            .db
            .add_message(
                &agent.id,
                "assistant",
                &description,
                Some("approval"),
                Some(card),
            )
            .inspect_err(|_| {
                let _ = self.db.resolve_approval(&approval.id, "expired");
            })?;
        let _ = self.events.send(ServerEvent::MessageCreated(msg));
        let _ = self
            .events
            .send(ServerEvent::ApprovalUpdated(approval.clone()));
        if let Some(updated) = self
            .db
            .update_run_status(&run.id, "waiting_approval", Some(session_id), None, None)
            .ok()
            .flatten()
        {
            let _ = self.events.send(ServerEvent::RunUpdated(updated));
        }
        if let Some(updated_agent) = self
            .db
            .update_agent_runtime(&agent.id, "needs_input", None, None, 0)
            .ok()
            .flatten()
        {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }
        self.record_run_event(
            &run.id,
            kind,
            serde_json::json!({ "approvalId": approval.id, "action": action_kind, "phase": "asked" }),
        );

        loop {
            if cancel.load(Ordering::SeqCst) {
                if let Ok(Some(updated)) = self.db.resolve_approval(&approval.id, "expired") {
                    let _ = self.events.send(ServerEvent::ApprovalUpdated(updated));
                }
                client.interrupt(session_id).await;
                return Err(anyhow!("Run cancelled by user"));
            }
            let current = self
                .db
                .get_approval(&approval.id)?
                .ok_or_else(|| anyhow!("Input request disappeared"))?;
            if current.status == "pending" {
                tokio::time::sleep(Duration::from_millis(250)).await;
                continue;
            }
            if question {
                let answers = if current.status == "answered" {
                    Some(
                        current
                            .payload
                            .get("answers")
                            .ok_or_else(|| anyhow!("Missing stored answers"))?,
                    )
                } else {
                    None
                };
                if form {
                    let answer = answers
                        .map(|a| questions::form_answer(&request, a))
                        .transpose()?;
                    client.reply_form(session_id, &request_id, answer).await?;
                } else {
                    client
                        .reply_question(session_id, &request_id, answers)
                        .await?;
                }
            } else {
                let reply = if current.status == "approved" {
                    "once"
                } else {
                    "reject"
                };
                client
                    .reply_permission(session_id, &request_id, reply)
                    .await?;
            }
            // OpenCode 1.19.6 emits tool.failed without an end-of-turn event
            // on rejection. Close this turn before admitting another prompt.
            if matches!(current.status.as_str(), "dismissed" | "denied" | "expired") {
                self.record_run_event(
                    &run.id,
                    kind,
                    serde_json::json!({"approvalId":approval.id, "phase":current.status}),
                );
                cancel.store(true, Ordering::SeqCst);
                return Err(anyhow!("Input request closed"));
            }
            break;
        }

        if let Some(updated) = self
            .db
            .update_run_status(&run.id, "running", Some(session_id), None, None)
            .ok()
            .flatten()
        {
            let _ = self.events.send(ServerEvent::RunUpdated(updated));
        }
        if let Some(updated_agent) = self
            .db
            .update_agent_runtime(&agent.id, "working", None, None, 0)
            .ok()
            .flatten()
        {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }
        self.record_run_event(
            &run.id,
            kind,
            serde_json::json!({ "approvalId": approval.id, "phase": "resolved" }),
        );
        Ok(())
    }

    /// Advance a routine's schedule after a finished run.
    /// - Success/cancelled: next slot from the schedule, attempts reset.
    /// - Failure: retry with exponential backoff up to 3 attempts, then
    ///   skip to the next scheduled slot (error retained for visibility).
    /// - Triggered runs never perturb the schedule.
    fn advance_routine(&self, routine_id: &str, outcome: RoutineOutcome, trigger: bool) {
        let Some(routine) = self.db.get_routine(routine_id).ok().flatten() else {
            return;
        };
        let now = Utc::now();
        let next_slot = crate::scheduler::compute_next_run(
            &routine.schedule_kind,
            routine.interval_seconds,
            routine.schedule_time.as_deref(),
            routine.timezone.as_deref(),
            now,
        );
        if trigger {
            match outcome {
                RoutineOutcome::Success => {
                    let _ = self.db.set_routine_schedule(
                        routine_id,
                        &routine.next_run_at.clone(),
                        0,
                        None,
                    );
                }
                RoutineOutcome::Failed(e) => {
                    let _ = self.db.set_routine_schedule(
                        routine_id,
                        &routine.next_run_at.clone(),
                        routine.attempts,
                        Some(e),
                    );
                }
                RoutineOutcome::Cancelled => {}
            }
            return;
        }
        let (next, attempts, last_error) = match outcome {
            RoutineOutcome::Success | RoutineOutcome::Cancelled => (next_slot, 0, None),
            RoutineOutcome::Failed(e) => {
                let attempts = routine.attempts + 1;
                if attempts < 3 {
                    (
                        now + chrono::Duration::seconds(crate::scheduler::backoff_seconds(
                            attempts,
                        )),
                        attempts,
                        Some(e.to_string()),
                    )
                } else {
                    (next_slot, 0, Some(e.to_string()))
                }
            }
        };
        if let Ok(Some(updated)) = self.db.set_routine_schedule(
            routine_id,
            &next.to_rfc3339(),
            attempts,
            last_error.as_deref(),
        ) {
            let _ = self.events.send(ServerEvent::RoutineUpdated(updated));
        }
    }

    /// Bounded, deterministic goal-progress extraction: if a successful
    /// routine's reply reports "<goal title> … NN%" on a line, record that
    /// progress (audited). No fragile NLP — the convention is explicit.
    fn scan_goal_progress(&self, agent: &Agent, text: &str) {
        let Ok(goals) = self.db.list_goals(Some(&agent.id)) else {
            return;
        };
        for goal in goals.iter().filter(|g| g.status == "active") {
            for line in text.lines() {
                if !line.to_lowercase().contains(&goal.title.to_lowercase()) {
                    continue;
                }
                if let Some(pct) = parse_percent(line) {
                    if pct != goal.progress {
                        if let Ok(Some(_)) = self.db.update_goal_progress(&goal.id, pct, None) {
                            if let Ok(audit) = self.db.add_audit(
                                Some(&agent.id),
                                "goal_progress",
                                &format!(
                                    "Goal '{}' progress updated to {}% (reported by routine)",
                                    goal.title, pct
                                ),
                                None,
                            ) {
                                let _ = self.events.send(ServerEvent::AuditLogged(audit));
                            }
                        }
                    }
                    break;
                }
            }
        }
    }

    fn finish_run_succeeded(
        &self,
        run: &Run,
        agent: &Agent,
        job: &RunJob,
        text: &str,
        session_id: Option<&str>,
    ) {
        let (card_type, card) = match job {
            RunJob::Chat => (None, None),
            RunJob::Routine {
                routine_id,
                trigger: _,
            } => {
                let routine = self.db.get_routine(routine_id).ok().flatten();
                (
                    Some("routine"),
                    Some(serde_json::json!({
                        "title": format!("Routine: {}", routine.as_ref().map(|r| r.title.clone()).unwrap_or_else(|| run.title.clone())),
                        "schedule": routine.as_ref().map(|r| r.schedule_label.clone()).unwrap_or_default(),
                        "items": [truncate_preview(text)],
                    })),
                )
            }
        };
        if let Ok(msg) = self
            .db
            .add_message(&agent.id, "assistant", text, card_type, card)
        {
            let _ = self.events.send(ServerEvent::MessageCreated(msg));
        }
        match job {
            RunJob::Chat => {
                if let Ok(audit) = self.db.add_audit(
                    Some(&agent.id),
                    "message_turn",
                    &format!("{} replied to user prompt", agent.name),
                    Some(&truncate_preview(&run.prompt_preview)),
                ) {
                    let _ = self.events.send(ServerEvent::AuditLogged(audit));
                }
                // Background consolidation once enough new user turns have
                // accumulated since this agent's last dreaming pass.
                if let Some(since) = self.memory.file_updated_at(Some(&agent.id), "learnings.md") {
                    if let Ok(n) = self.db.count_user_messages_since(&agent.id, &since) {
                        if n >= 6 {
                            let engine = self.clone();
                            let agent_id = agent.id.clone();
                            tokio::spawn(async move {
                                if let Err(e) = engine.trigger_dream(&agent_id).await {
                                    tracing::warn!(
                                        "Background dreaming for {agent_id} failed: {e}"
                                    );
                                }
                            });
                        }
                    }
                }
            }
            RunJob::Routine {
                routine_id,
                trigger,
            } => {
                if let Ok(Some(routine)) = self.db.get_routine(routine_id) {
                    let task_title = routine.title.clone();
                    if let Ok(task) = self.db.upsert_task(
                        &agent.id,
                        &task_title,
                        &format!("Completed · {}", routine.schedule_label),
                        "ready_for_review",
                    ) {
                        let _ = self.events.send(ServerEvent::TaskUpdated(task));
                    }
                }
                self.scan_goal_progress(agent, text);
                self.advance_routine(routine_id, RoutineOutcome::Success, *trigger);
                if let Ok(audit) = self.db.add_audit(
                    Some(&agent.id),
                    "routine_run",
                    &format!("Executed routine '{}'", run.title),
                    None,
                ) {
                    let _ = self.events.send(ServerEvent::AuditLogged(audit));
                }
            }
        }
        if let Some(updated) = self
            .db
            .update_run_status(
                &run.id,
                "succeeded",
                session_id,
                None,
                Some(&truncate_preview(text)),
            )
            .ok()
            .flatten()
        {
            let _ = self.events.send(ServerEvent::RunUpdated(updated));
        }
        let unread = if matches!(job, RunJob::Routine { .. }) {
            1
        } else {
            0
        };
        if let Some(updated_agent) = self
            .db
            .update_agent_runtime(
                &agent.id,
                "idle",
                session_id.filter(|_| run.routine_id.is_none()),
                Some(&truncate_preview(text)),
                unread,
            )
            .ok()
            .flatten()
        {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }
    }

    fn finish_run_failed(&self, run: &Run, agent: &Agent, job: &RunJob, error: &anyhow::Error) {
        let err_text = format!("This turn failed.\n\n{error}");
        if let Ok(msg) = self
            .db
            .add_message(&agent.id, "system", &err_text, Some("error"), None)
        {
            let _ = self.events.send(ServerEvent::MessageCreated(msg));
        }
        let (audit_type, summary) = match job {
            RunJob::Chat => ("turn_failed", format!("{} turn failed", agent.name)),
            RunJob::Routine {
                routine_id,
                trigger,
            } => {
                if let Ok(task) = self.db.upsert_task(
                    &agent.id,
                    &run.title,
                    &format!("Failed · {}", truncate_preview(&error.to_string())),
                    "needs_input",
                ) {
                    let _ = self.events.send(ServerEvent::TaskUpdated(task));
                }
                self.advance_routine(
                    routine_id,
                    RoutineOutcome::Failed(&error.to_string()),
                    *trigger,
                );
                ("routine_failed", format!("Routine '{}' failed", run.title))
            }
        };
        if let Ok(audit) = self.db.add_audit(
            Some(&agent.id),
            audit_type,
            &summary,
            Some(&truncate_preview(&error.to_string())),
        ) {
            let _ = self.events.send(ServerEvent::AuditLogged(audit));
        }
        if let Some(updated) = self
            .db
            .update_run_status(
                &run.id,
                "failed",
                None,
                Some(&truncate_preview(&error.to_string())),
                None,
            )
            .ok()
            .flatten()
        {
            let _ = self.events.send(ServerEvent::RunUpdated(updated));
        }
        let unread = if matches!(job, RunJob::Routine { .. }) {
            1
        } else {
            0
        };
        if let Some(updated_agent) = self
            .db
            .update_agent_runtime(&agent.id, "idle", None, None, unread)
            .ok()
            .flatten()
        {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }
    }

    fn finish_run_cancelled(&self, run: &Run, agent: &Agent, job: &RunJob) {
        if let Ok(msg) = self.db.add_message(
            &agent.id,
            "system",
            "Turn cancelled.",
            Some("cancelled"),
            None,
        ) {
            let _ = self.events.send(ServerEvent::MessageCreated(msg));
        }
        if let RunJob::Routine {
            routine_id,
            trigger,
        } = job
        {
            self.advance_routine(routine_id, RoutineOutcome::Cancelled, *trigger);
        }
        if let Ok(audit) = self.db.add_audit(
            Some(&agent.id),
            "run_cancelled",
            &format!("Run '{}' cancelled", run.title),
            None,
        ) {
            let _ = self.events.send(ServerEvent::AuditLogged(audit));
        }
        if let Some(updated) = self
            .db
            .update_run_status(&run.id, "cancelled", None, None, None)
            .ok()
            .flatten()
        {
            let _ = self.events.send(ServerEvent::RunUpdated(updated));
        }
        if let Some(updated_agent) = self
            .db
            .update_agent_runtime(&agent.id, "idle", None, None, 0)
            .ok()
            .flatten()
        {
            let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
        }
    }

    /// Request cancellation of a queued/running/waiting run. The executor
    /// observes the flag, interrupts the OpenCode session, and finalizes the
    /// run as cancelled. Returns the run's current persisted state.
    pub async fn cancel_run(&self, run_id: &str) -> Result<Option<Run>> {
        let run = self
            .db
            .get_run(run_id)?
            .ok_or_else(|| anyhow!("Run not found: {run_id}"))?;
        if !matches!(
            run.status.as_str(),
            "queued" | "running" | "waiting_approval"
        ) {
            return Ok(Some(run));
        }
        self.db.cancel_checkpoint(run_id)?;
        if let Some(flag) = self.run_cancels.lock().await.get(run_id).cloned() {
            flag.store(true, Ordering::SeqCst);
        }
        if let (Ok(Some(agent)), Some(session_id)) = (
            self.db.get_agent(&run.agent_id),
            run.opencode_session_id.as_deref(),
        ) {
            let ws = self.resolve_workspace(&agent).await;
            let (client, _) = self.client_for_workspace(&ws).await;
            client.interrupt(session_id).await;
        }
        self.db.get_run(run_id)
    }

    /// Expire approvals that have waited too long without a decision. Runs
    /// waiting on an expired approval are told to skip the step by their
    /// executors (single delivery point), so this only flips state + audits.
    pub async fn expire_stale_approvals(&self) -> Result<usize> {
        let cutoff = (chrono::Utc::now() - chrono::Duration::minutes(10)).to_rfc3339();
        let stale = self.db.list_pending_approvals_before(&cutoff)?;
        let mut count = 0;
        for a in stale {
            if let Ok(Some(updated)) = self.db.resolve_approval(&a.id, "expired") {
                let _ = self
                    .events
                    .send(ServerEvent::ApprovalUpdated(updated.clone()));
                if let Ok(audit) = self.db.add_audit(
                    Some(&updated.agent_id),
                    "approval_expired",
                    &format!("Request '{}' expired without a decision", updated.title),
                    None,
                ) {
                    let _ = self.events.send(ServerEvent::AuditLogged(audit));
                }
                count += 1;
            }
        }
        Ok(count)
    }

    pub async fn run_routine_now(&self, routine_id: &str) -> Result<Routine> {
        self.enqueue_routine(routine_id, "routine", false).await
    }

    /// Fire a routine immediately as an event trigger (webhook/manual):
    /// same execution path as a scheduled run, but finishing does not
    /// advance or otherwise perturb the routine's schedule.
    pub async fn fire_routine_trigger(&self, routine_id: &str) -> Result<Routine> {
        self.enqueue_routine(routine_id, "trigger", true).await
    }

    async fn enqueue_routine(
        &self,
        routine_id: &str,
        kind: &str,
        trigger: bool,
    ) -> Result<Routine> {
        let routine = self
            .db
            .get_routine(routine_id)?
            .ok_or_else(|| anyhow!("Routine not found: {}", routine_id))?;

        if self.db.is_kill_switch_paused().unwrap_or(true) {
            return Err(anyhow!(
                "Kill switch is active; resume OpenBud before running routines."
            ));
        }

        if self.db.has_active_routine_run(&routine.id)? {
            return Err(anyhow!(
                "Routine '{}' already has an active run",
                routine.title
            ));
        }

        let agent = self
            .db
            .get_agent(&routine.agent_id)?
            .ok_or_else(|| anyhow!("Agent not found for routine"))?;

        let prompt = self.compose_prompt(
            &agent,
            &routine.prompt,
            &format!("[Scheduled Routine: {}]\n{}", routine.title, routine.prompt),
        );
        // Durable run, same execution path as chat. The schedule advances
        // when the run finishes (see finishers), never on enqueue.
        let run = self.db.enqueue(
            &agent.id,
            kind,
            &routine.title,
            Some(&routine.id),
            &truncate_preview(&routine.prompt),
            Some((&routine.prompt, &self.resolve_workspace(&agent).await)),
        )?;
        let _ = self.events.send(ServerEvent::RunUpdated(run.clone()));
        self.spawn_run(
            run.id,
            prompt,
            RunJob::Routine {
                routine_id: routine.id.clone(),
                trigger,
            },
        )
        .await;
        Ok(routine)
    }

    pub async fn resolve_approval(&self, id: &str, approved: bool) -> Result<ApprovalRequest> {
        let existing = self
            .db
            .get_approval(id)?
            .ok_or_else(|| anyhow!("Approval request not found: {}", id))?;
        if existing.action_kind == "question" {
            return Err(anyhow!("Use the question response endpoint"));
        }
        if existing.status != "pending" {
            return Err(anyhow!("Approval already resolved ({})", existing.status));
        }
        // Live approvals are delivered to OpenCode by the waiting executor
        // (single delivery point). This only records the decision.
        let live = existing
            .payload
            .get("permission_request_id")
            .and_then(|v| v.as_str())
            .is_some();
        let status = if approved { "approved" } else { "denied" };
        let req = self
            .db
            .resolve_approval(id, status)?
            .ok_or_else(|| anyhow!("Approval request not found: {}", id))?;
        let _ = self.events.send(ServerEvent::ApprovalUpdated(req.clone()));

        if !live {
            let reply = format!("{} · {}", req.title, status);
            if let Some(updated_agent) =
                self.db
                    .update_agent_runtime(&req.agent_id, "idle", None, Some(&reply), 0)?
            {
                let _ = self.events.send(ServerEvent::AgentUpdated(updated_agent));
            }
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

    /// Model-backed memory consolidation ("dreaming") for one agent:
    /// distills recent conversation into durable learnings via an ephemeral
    /// OpenCode session, deduplicating against existing learnings and
    /// flagging contradictions. Fails truthfully when OpenCode is down.
    pub async fn trigger_dream(&self, agent_id: &str) -> Result<MemoryFile> {
        let agent = self
            .db
            .get_agent(agent_id)?
            .ok_or_else(|| anyhow!("Agent not found: {agent_id}"))?;
        let recent = self.db.recent_messages_for_agent(agent_id, 30)?;
        if recent.is_empty() {
            return Err(anyhow!(
                "No conversations yet for {} — nothing to consolidate",
                agent.name
            ));
        }
        let existing = self.memory.read_file(Some(agent_id), "learnings.md");
        // Newest-first transcript, capped (~12k chars), presented oldest-first.
        let mut transcript = String::new();
        let mut budget = 12_000usize;
        for m in recent.iter() {
            let line = format!(
                "[{}] {}: {}\n",
                m.created_at,
                m.role,
                m.content.chars().take(400).collect::<String>()
            );
            if line.len() > budget {
                break;
            }
            budget -= line.len();
            transcript.push_str(&line);
        }
        let prompt = format!(
            "{}\n\nYou are consolidating long-term memory for the companion \"{}\".\n\n## Existing learnings.md\n{}\n\n## Recent conversation (newest first)\n{}\n\n## Task\nWrite ONLY the new consolidated memory section in Markdown (max 40 lines, no code fences, no preamble): durable facts, preferences, projects, goals and lessons worth remembering across sessions. Deduplicate against the existing learnings. If recent conversation contradicts existing learnings, include a line starting with \"> CONFLICT:\" describing both sides.",
            agent.system_prompt,
            agent.name,
            if existing.trim().is_empty() {
                "(empty)"
            } else {
                existing.trim()
            },
            transcript
        );

        let workspace_key = self.resolve_workspace(&agent).await;
        let (client, port) = self.client_for_workspace(&workspace_key).await;
        let (connected, err) = client.ensure_running(port, &workspace_key).await;
        if !connected {
            return Err(anyhow!(
                "OpenCode runtime unreachable at {}: {}. Memory consolidation was NOT run.",
                client.base_url(),
                err.unwrap_or_else(|| "no error detail".to_string())
            ));
        }
        let session_id = client
            .create_session(&workspace_key)
            .await
            .map_err(|e| anyhow!("Failed to create consolidation session: {e}"))?;
        let outcome = async {
            client
                .prepare_model(&session_id, agent.model.as_deref())
                .await?;
            let mut events = client
                .events_stream()
                .await
                .map_err(|e| anyhow!("Failed to subscribe to OpenCode events: {e}"))?;
            client
                .prompt_async(&session_id, &prompt)
                .await
                .map_err(|e| anyhow!("Consolidation prompt failed: {e}"))?;
            let never = Arc::new(AtomicBool::new(false));
            self.collect_turn_text(
                &client,
                &session_id,
                &mut events,
                None,
                &agent,
                &workspace_key,
                &never,
                Instant::now() + Duration::from_secs(180),
            )
            .await
        }
        .await;
        client.delete_session(&session_id).await;
        let text = outcome?;

        let heading = format!(
            "Dreaming Pass ({})",
            chrono::Utc::now().format("%Y-%m-%d %H:%M UTC")
        );
        let file = self.memory.append_learnings(agent_id, &heading, &text)?;
        let audit = self.db.add_audit(
            Some(agent_id),
            "memory_dream",
            &format!("Completed memory dreaming consolidation for {}", agent.name),
            Some("Updated agents/<id>/learnings.md"),
        )?;
        let _ = self.events.send(ServerEvent::AuditLogged(audit));
        Ok(file)
    }
}

/// What a spawned run is for; determines how its outcome is surfaced
/// (chat reply vs routine card + schedule advancement).
enum RunJob {
    Chat,
    Routine { routine_id: String, trigger: bool },
}

/// How a routine run ended, for schedule advancement.
enum RoutineOutcome<'a> {
    Success,
    Failed(&'a str),
    Cancelled,
}

/// First "<digits>%" value in a line, bounded to 0..=100.
fn parse_percent(line: &str) -> Option<i64> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'%' {
                if let Ok(v) = line[start..i].parse::<i64>() {
                    if (0..=100).contains(&v) {
                        return Some(v);
                    }
                }
            }
            continue;
        }
        i += 1;
    }
    None
}

/// Bound the size of raw event payloads persisted on runs.
fn trunc_payload(data: &serde_json::Value) -> serde_json::Value {
    let s = serde_json::to_string(data).unwrap_or_default();
    if s.chars().count() <= 4096 {
        data.clone()
    } else {
        serde_json::json!({
            "truncated": true,
            "preview": s.chars().take(512).collect::<String>(),
        })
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
        assert!(agents.is_empty());
        engine.db.install_test_agents();

        let files = engine.memory.list().unwrap();
        assert_eq!(files.len(), 4);

        // Dreaming requires a reachable OpenCode; with spawn disabled on a
        // dead port it must fail truthfully rather than fabricate learnings.
        assert!(engine.trigger_dream("chief-of-staff").await.is_err());
    }

    #[tokio::test]
    async fn boot_reconciles_interrupted_runs_and_stale_statuses() {
        let tmp = TempDir::new().unwrap();
        let data = tmp.path().join("data");
        {
            let engine =
                OpenBudEngine::init_inner(data.clone(), tmp.path().to_path_buf(), 49998, false)
                    .await
                    .unwrap();
            engine.db.install_test_agents();
            let run = engine
                .db
                .create_run("chief-of-staff", "chat", "unfinished turn", None, "prompt")
                .unwrap();
            engine
                .db
                .update_run_status(&run.id, "running", None, None, None)
                .unwrap();
            engine
                .db
                .update_agent_runtime("chief-of-staff", "working", None, None, 0)
                .unwrap();
            // Engine dropped here = application shutdown mid-run.
        }
        let engine = OpenBudEngine::init_inner(data, tmp.path().to_path_buf(), 49998, false)
            .await
            .unwrap();
        let runs = engine.db.list_runs(Some("chief-of-staff"), 5).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].status, "interrupted");
        assert!(runs[0].error.as_deref().unwrap_or("").contains("restart"));
        let agent = engine.db.get_agent("chief-of-staff").unwrap().unwrap();
        assert_eq!(agent.status, "idle", "stale working status reset on boot");
        let audit = engine.db.list_audit_logs(10).unwrap();
        assert!(audit.iter().any(|a| a.event_type == "recovery_reconcile"));
    }
}
