use anyhow::{anyhow, bail, Result};
use futures::StreamExt;
use reqwest::Client;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::{info, warn};

/// One frame from the `GET /api/event` stream: a `{type, data}` envelope.
#[derive(Debug, Clone)]
pub struct OpenCodeEvent {
    pub event_type: String,
    pub data: Value,
}

impl OpenCodeEvent {
    pub fn session_id(&self) -> Option<&str> {
        self.data
            .get("sessionID")
            .and_then(|v| v.as_str())
            .or_else(|| {
                self.data
                    .get("request")
                    .and_then(|r| r.get("sessionID"))
                    .and_then(|v| v.as_str())
            })
    }
}

#[derive(Clone)]
pub struct OpenCodeClient {
    base_url: String,
    http: Client,
    child: Arc<Mutex<Option<Child>>>,
    allow_spawn: bool,
    log_path: Option<PathBuf>,
}

impl OpenCodeClient {
    pub fn new(base_url: String, allow_spawn: bool) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .expect("reqwest client");
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            http,
            child: Arc::new(Mutex::new(None)),
            allow_spawn,
            log_path: None,
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Where the spawned server's stdout/stderr go (appended). Set before the
    /// client is cloned into the engine; defaults to discarding output.
    pub fn set_log_path(&mut self, path: PathBuf) {
        self.log_path = Some(path);
    }

    /// Checks whether `opencode serve` is reachable. If not, attempts to spawn it locally.
    pub async fn ensure_running(&self, port: u16, workspace_dir: &str) -> (bool, Option<String>) {
        if self.health_check().await {
            return (true, None);
        }

        if !self.allow_spawn {
            return (
                false,
                Some("OpenCode unreachable (spawning disabled for this profile)".to_string()),
            );
        }

        // Try spawning `opencode serve --hostname 127.0.0.1 --port <port>`
        let spawn_result = {
            let mut guard = self.child.lock().unwrap();
            if guard.is_none() {
                let mut cmd = Command::new("opencode");
                cmd.arg("serve")
                    .arg("--hostname")
                    .arg("127.0.0.1")
                    .arg("--port")
                    .arg(port.to_string())
                    .current_dir(workspace_dir);
                let log_stdio = |path: &PathBuf| -> Stdio {
                    match std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(path)
                    {
                        Ok(f) => Stdio::from(f),
                        Err(_) => Stdio::null(),
                    }
                };
                let (out_stdio, err_stdio) = match &self.log_path {
                    Some(path) => (log_stdio(path), log_stdio(path)),
                    None => (Stdio::null(), Stdio::null()),
                };
                cmd.stdout(out_stdio).stderr(err_stdio);
                match cmd.spawn() {
                    Ok(child) => {
                        *guard = Some(child);
                        info!("Spawned opencode serve on 127.0.0.1:{}", port);
                        Ok(())
                    }
                    Err(e) => {
                        warn!("Could not spawn opencode serve: {}", e);
                        Err(e.to_string())
                    }
                }
            } else {
                Ok(())
            }
        };

        if let Err(err) = spawn_result {
            return (false, Some(format!("opencode CLI unavailable: {}", err)));
        }

        // Wait briefly for the server to bind
        for _ in 0..10 {
            tokio::time::sleep(Duration::from_millis(300)).await;
            if self.health_check().await {
                return (true, None);
            }
        }

        (
            false,
            Some("opencode serve did not respond on health check".to_string()),
        )
    }

    pub async fn health_check(&self) -> bool {
        let candidates = [
            format!("{}/api/info", self.base_url),
            format!("{}/global/health", self.base_url),
        ];
        for url in candidates {
            if let Ok(resp) = self
                .http
                .get(&url)
                .timeout(Duration::from_secs(2))
                .send()
                .await
            {
                if resp.status().is_success() {
                    return true;
                }
            }
        }
        false
    }

    /// `GET /api/info` — the server's version string, when it reports one.
    pub async fn info_version(&self) -> Option<String> {
        let resp = self
            .http
            .get(format!("{}/api/info", self.base_url))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body: Value = resp.json().await.ok()?;
        body.get("version")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    }

    /// `POST /api/session` pinned to a workspace directory; returns the id.
    pub async fn create_session(&self, directory: &str) -> Result<String> {
        let url = format!("{}/api/session", self.base_url);
        let resp = self
            .http
            .post(&url)
            .json(&json!({ "location": { "directory": directory } }))
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(anyhow!(
                "OpenCode create_session returned {}",
                resp.status()
            ));
        }
        let body: Value = resp.json().await?;
        body.get("id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| anyhow!("OpenCode session response missing id"))
    }

    /// `POST /api/session/{id}/prompt` — enqueues one turn and returns
    /// immediately; output and completion arrive on the event stream.
    pub async fn prompt_async(&self, session_id: &str, text: &str) -> Result<()> {
        let url = format!("{}/api/session/{}/prompt", self.base_url, session_id);
        let resp = self
            .http
            .post(&url)
            .json(&json!({ "text": text }))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(anyhow!("OpenCode prompt returned {}", resp.status()));
        }
        Ok(())
    }

    /// `POST /api/session/{id}/interrupt` — best-effort turn cancellation.
    pub async fn interrupt(&self, session_id: &str) {
        let _ = self
            .http
            .post(format!(
                "{}/api/session/{}/interrupt",
                self.base_url, session_id
            ))
            .json(&json!({}))
            .timeout(Duration::from_secs(5))
            .send()
            .await;
    }

    pub async fn delete_session(&self, session_id: &str) {
        let _ = self
            .http
            .delete(format!("{}/api/session/{}", self.base_url, session_id))
            .timeout(Duration::from_secs(5))
            .send()
            .await;
    }

    /// `POST /api/session/{id}/model` — pin a model as `{id, providerID}`.
    pub async fn set_model(
        &self,
        session_id: &str,
        model_id: &str,
        provider_id: &str,
    ) -> Result<()> {
        let resp = self
            .http
            .post(format!(
                "{}/api/session/{}/model",
                self.base_url, session_id
            ))
            .json(&json!({ "model": { "id": model_id, "providerID": provider_id } }))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(anyhow!("OpenCode set_model returned {}", resp.status()));
        }
        Ok(())
    }

    /// `POST /api/session/{id}/permission/{request}/reply` — decision is
    /// "once" | "always" | "reject". Execution resumes only when this call
    /// succeeds; recording a decision without it would be a lie.
    pub async fn reply_permission(
        &self,
        session_id: &str,
        request_id: &str,
        decision: &str,
    ) -> Result<()> {
        let resp = self
            .http
            .post(format!(
                "{}/api/session/{}/permission/{}/reply",
                self.base_url, session_id, request_id
            ))
            .json(&json!({ "decision": decision }))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(anyhow!(
                "OpenCode permission reply returned {}",
                resp.status()
            ));
        }
        Ok(())
    }

    /// `GET /api/model` — catalogue entries (bare array or `{data}` envelope).
    pub async fn list_models(&self) -> Result<Vec<Value>> {
        let resp = self
            .http
            .get(format!("{}/api/model", self.base_url))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(anyhow!("OpenCode model list returned {}", resp.status()));
        }
        let body: Value = resp.json().await?;
        if let Some(arr) = body.as_array() {
            return Ok(arr.clone());
        }
        if let Some(arr) = body.get("data").and_then(|d| d.as_array()) {
            return Ok(arr.clone());
        }
        Ok(Vec::new())
    }

    /// `GET /api/event` — subscribe to the server event stream. The returned
    /// channel closes when the stream ends or the server goes away.
    pub async fn events_stream(&self) -> Result<mpsc::Receiver<OpenCodeEvent>> {
        let resp = self
            .http
            .get(format!("{}/api/event", self.base_url))
            .send()
            .await?;
        if !resp.status().is_success() {
            bail!("OpenCode event stream returned {}", resp.status());
        }
        let (tx, rx) = mpsc::channel(512);
        tokio::spawn(async move {
            let mut stream = resp.bytes_stream();
            let mut buf = String::new();
            while let Some(chunk) = stream.next().await {
                let Ok(bytes) = chunk else { break };
                buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(idx) = buf.find('\n') {
                    let line: String = buf.drain(..=idx).collect();
                    let Some(data) = line.trim().strip_prefix("data:") else {
                        continue;
                    };
                    let Ok(v) = serde_json::from_str::<Value>(data.trim()) else {
                        continue;
                    };
                    let event_type = v
                        .get("type")
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .to_string();
                    let data = v.get("data").cloned().unwrap_or(Value::Null);
                    if tx.send(OpenCodeEvent { event_type, data }).await.is_err() {
                        return;
                    }
                }
            }
        });
        Ok(rx)
    }

    pub fn shutdown(&self) {
        let mut guard = self.child.lock().unwrap();
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

// No Drop-based cleanup: engine clones are held for the process lifetime by
// the scheduler and HTTP state, so strong-count heuristics never fire and
// orphan the server. Owners must call shutdown() explicitly on exit paths
// (server main ctrl_c, Tauri tray quit).
