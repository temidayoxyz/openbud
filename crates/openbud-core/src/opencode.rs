use anyhow::{anyhow, bail, Result};
use futures::StreamExt;
use reqwest::Client;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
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
            .or_else(|| self.data.pointer("/form/sessionID").and_then(Value::as_str))
            .or_else(|| {
                self.data
                    .get("request")
                    .and_then(|r| r.get("sessionID"))
                    .and_then(|v| v.as_str())
            })
    }
}

#[derive(Debug)]
pub(crate) struct MissingSession;
impl std::fmt::Display for MissingSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OpenCode session not found")
    }
}
impl std::error::Error for MissingSession {}

#[derive(Clone)]
pub struct OpenCodeClient {
    base_url: String,
    http: Client,
    flat_prompt: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
    allow_spawn: bool,
    starting: Arc<tokio::sync::Mutex<()>>,
    log_path: Option<PathBuf>,
    /// Per-client server password: handed to spawned servers via
    /// OPENCODE_SERVER_PASSWORD and sent as HTTP Basic auth on requests.
    password: String,
}

impl OpenCodeClient {
    pub fn new(base_url: String, allow_spawn: bool) -> Self {
        let password = uuid::Uuid::new_v4().to_string();
        let auth = format!(
            "Basic {}",
            base64_encode(format!("opencode:{password}").as_bytes())
        );
        let mut default_headers = reqwest::header::HeaderMap::new();
        if let Ok(value) = reqwest::header::HeaderValue::from_str(&auth) {
            default_headers.insert(reqwest::header::AUTHORIZATION, value);
        }
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(60))
            .default_headers(default_headers)
            .build()
            .expect("reqwest client");
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            http,
            flat_prompt: Arc::default(),
            child: Arc::new(Mutex::new(None)),
            allow_spawn,
            starting: Arc::new(tokio::sync::Mutex::new(())),
            log_path: None,
            password,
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
        let _starting = self.starting.lock().await;
        if self.health_check().await {
            return (true, None);
        }

        if !self.allow_spawn {
            return (
                false,
                Some("OpenCode unreachable (spawning disabled for this profile)".to_string()),
            );
        }

        // Two spawn cycles: after a crash/kill the first cycle may find a
        // lingering wrapper (e.g. a cmd shim whose node child died) still
        // holding the child slot while health fails. The second cycle kills
        // any unresponsive child and respawns cleanly. Without reaping, a
        // dead server would hold the slot forever and never recover.
        for _attempt in 0..2 {
            {
                let mut guard = self.child.lock().unwrap();
                if let Some(mut child) = guard.take() {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            warn!("opencode serve exited ({status}); respawning");
                        }
                        Ok(None) => {
                            warn!("opencode serve unresponsive; killing for respawn");
                            let _ = child.kill();
                            let _ = child.wait();
                        }
                        Err(_) => {}
                    }
                }
            }

            let spawn_result = {
                let mut guard = self.child.lock().unwrap();
                let (program, prefix) = resolve_opencode_program();
                let mut cmd = Command::new(&program);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
                }
                cmd.args(&prefix)
                    .arg("serve")
                    .arg("--hostname")
                    .arg("127.0.0.1")
                    .arg("--port")
                    .arg(port.to_string())
                    .env("OPENCODE_SERVER_PASSWORD", &self.password)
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
            };

            if let Err(err) = spawn_result {
                return (false, Some(format!("opencode CLI unavailable: {}", err)));
            }

            // Cold starts can exceed three seconds on Windows. Give a live
            // process time to initialize, but promptly reap a failed launch.
            let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
            while tokio::time::Instant::now() < deadline {
                tokio::time::sleep(Duration::from_millis(300)).await;
                if self.health_check().await {
                    return (true, None);
                }
                let mut child = self.child.lock().unwrap();
                let Some(process) = child.as_mut() else {
                    return (false, Some("OpenCode stopped".into()));
                };
                if let Ok(Some(_)) = process.try_wait() {
                    break;
                }
            }
        }

        (
            false,
            Some("opencode serve did not respond on health check".to_string()),
        )
    }

    pub async fn health_check(&self) -> bool {
        self.info_version().await.is_some()
    }

    pub async fn info_version(&self) -> Option<String> {
        // Some releases serve the HTML app with status 200 on unknown routes.
        for path in ["/global/health", "/api/info"] {
            let Ok(response) = self
                .http
                .get(format!("{}{path}", self.base_url))
                .timeout(Duration::from_secs(2))
                .send()
                .await
            else {
                continue;
            };
            if !response.status().is_success() {
                continue;
            }
            let Ok(body) = response.json::<Value>().await else {
                continue;
            };
            let info = body.get("data").unwrap_or(&body);
            if info.get("healthy").and_then(Value::as_bool) == Some(false) {
                return None;
            }
            if let Some(version) = info.get("version").and_then(Value::as_str) {
                return Some(version.to_owned());
            }
        }
        None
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
        // v2 wraps responses in a {data: ...} envelope.
        let inner = body.get("data").cloned().unwrap_or(body);
        inner
            .get("id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| anyhow!("OpenCode session response missing id"))
    }

    /// `POST /api/session/{id}/prompt` — enqueues one turn and returns
    /// immediately; output and completion arrive on the event stream.
    pub async fn prompt_async(&self, session_id: &str, text: &str) -> Result<()> {
        let url = format!("{}/api/session/{}/prompt", self.base_url, session_id);
        // 1.19.6 requires prompt.text, whereas 2.6.7 requires top-level text.
        // Learn per server, including when a runtime is replaced in place.
        let mut flat = self.flat_prompt.load(Ordering::Relaxed);
        for attempt in 0..2 {
            let payload = if flat {
                json!({ "text": text })
            } else {
                json!({ "prompt": { "text": text } })
            };
            let resp = self.http.post(&url).json(&payload).send().await?;
            let status = resp.status();
            if status.is_success() {
                self.flat_prompt.store(flat, Ordering::Relaxed);
                return Ok(());
            }
            if status == reqwest::StatusCode::NOT_FOUND {
                return Err(MissingSession.into());
            }
            if status != reqwest::StatusCode::BAD_REQUEST {
                bail!("OpenCode prompt returned {status}");
            }
            // Only schema rejection proves the request was never admitted.
            // Do not persist raw diagnostics, which may echo private input.
            let error = resp.json::<Value>().await.unwrap_or_default();
            let missing = if flat { "prompt" } else { "text" };
            if attempt == 0
                && error["_tag"] == "InvalidRequestError"
                && error["kind"] == "Payload"
                && error["message"] == format!("Missing key\n  at [\"{missing}\"]")
            {
                flat = !flat;
                continue;
            }
            break;
        }
        bail!("OpenCode rejected the prompt (400 Bad Request). Check the runtime in Settings and the model in Chat.")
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

    pub async fn prepare_model(&self, session_id: &str, configured: Option<&str>) -> Result<()> {
        let mut models = self.available_models().await?;
        let fallback = std::env::var("OPENBUD_MODEL").ok();
        if let Some(model) = configured
            .filter(|s| !s.trim().is_empty())
            .or(fallback.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let (provider, id) = model.split_once('/').unwrap_or(("opencode", model));
            let key = format!("{provider}/{id}");
            for delay in [500, 1500] {
                if models.contains(&key) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(delay)).await;
                models = self.available_models().await?;
            }
            anyhow::ensure!(
                models.contains(&key),
                "Model {model} is unavailable in OpenCode. Check the provider and model ID."
            );
            return self.set_model(session_id, id, provider).await;
        }
        // A prompt may be admitted but never generate a step without a model.
        if models.is_empty() {
            bail!("OpenCode reports no models. Configure a provider and set OPENBUD_MODEL=provider/model or select a companion model.");
        }
        Ok(())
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
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(MissingSession.into());
        }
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
            .json(&if self.flat_prompt.load(Ordering::Relaxed) {
                json!({ "decision": decision })
            } else {
                json!({ "reply": decision })
            })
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

    pub async fn reply_form(&self, session: &str, form: &str, answer: Option<Value>) -> Result<()> {
        let mut url = reqwest::Url::parse(&self.base_url)?;
        url.path_segments_mut()
            .map_err(|_| anyhow!("Invalid server URL"))?
            .extend(["api", "session", session, "form", form]);
        let req = match answer {
            Some(answer) => {
                url.path_segments_mut().unwrap().push("reply");
                self.http.post(url).json(&json!({"answer":answer}))
            }
            None => self.http.delete(url),
        };
        req.send().await?.error_for_status()?;
        Ok(())
    }

    pub async fn reply_question(
        &self,
        session: &str,
        request: &str,
        answers: Option<&Value>,
    ) -> Result<()> {
        let action = if answers.is_some() { "reply" } else { "reject" };
        let mut req = self.http.post(format!(
            "{}/api/session/{session}/question/{request}/{action}",
            self.base_url
        ));
        if let Some(values) = answers {
            req = req.json(&json!({"answers":values}));
        }
        let response = req.send().await?;
        if !response.status().is_success() {
            bail!("OpenCode question {action} returned {}", response.status());
        }
        Ok(())
    }

    pub async fn mcp_status(&self) -> Result<std::collections::BTreeMap<String, String>> {
        let raw: Value = self
            .http
            .get(format!("{}/mcp", self.base_url))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let servers = raw
            .as_object()
            .ok_or_else(|| anyhow!("Unsupported MCP status response"))?;
        servers
            .iter()
            .map(|(id, entry)| {
                let state = entry
                    .get("status")
                    .and_then(Value::as_str)
                    .ok_or_else(|| anyhow!("Missing MCP server status"))?;
                Ok((id.clone(), state.to_owned()))
            })
            .collect()
    }

    pub async fn set_mcp(&self, id: &str, enabled: bool) -> Result<()> {
        anyhow::ensure!(
            self.mcp_status().await?.contains_key(id),
            "Unknown MCP server"
        );
        let mut url = reqwest::Url::parse(&self.base_url)?;
        url.path_segments_mut()
            .map_err(|_| anyhow!("Invalid server URL"))?
            .extend(["mcp", id, if enabled { "connect" } else { "disconnect" }]);
        self.http.post(url).send().await?.error_for_status()?;
        Ok(())
    }

    // Provider discovery can return a partial first page. Only expose IDs.
    pub async fn available_models(&self) -> Result<Vec<String>> {
        let mut previous = Vec::new();
        for delay in [0, 500, 1000, 1500, 2500] {
            tokio::time::sleep(Duration::from_millis(delay)).await;
            let models: Vec<_> = self
                .list_models()
                .await?
                .iter()
                .filter_map(|m| {
                    Some(format!(
                        "{}/{}",
                        m.get("providerID")?.as_str()?,
                        m.get("id")?.as_str()?
                    ))
                })
                .collect();
            if !models.is_empty() && previous == models {
                return Ok(models);
            }
            previous = models;
        }
        Ok(previous)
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
            .timeout(Duration::from_secs(7500))
            .send()
            .await?;
        if !resp.status().is_success() {
            bail!("OpenCode event stream returned {}", resp.status());
        }
        let (tx, rx) = mpsc::channel(512);
        tokio::spawn(async move {
            let mut stream = resp.bytes_stream();
            let mut buf = Vec::new();
            loop {
                let chunk = tokio::select! {
                    _ = tx.closed() => return,
                    chunk = stream.next() => chunk,
                };
                let Some(Ok(bytes)) = chunk else { break };
                buf.extend_from_slice(&bytes);
                while let Some(idx) = buf.iter().position(|b| *b == b'\n') {
                    let Ok(line) = String::from_utf8(buf.drain(..=idx).collect()) else {
                        return;
                    };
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
                if buf.len() > 8 * 1024 * 1024 {
                    return;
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

/// Locate the `opencode` executable. Windows npm installs expose it only as
/// `.cmd`/`.ps1` shims, which `CreateProcess` cannot resolve by bare name —
/// and a GUI-launched app may not even have npm on PATH. Resolution order:
/// OPENCODE_BIN env, PATH (.exe/.cmd/.bat), %APPDATA%\npm, ~/.opencode/bin.
/// `.cmd`/`.bat` launchers run via `cmd /c`.
fn resolve_opencode_program() -> (String, Vec<String>) {
    if let Ok(explicit) = std::env::var("OPENCODE_BIN") {
        if !explicit.trim().is_empty() {
            return (explicit, Vec::new());
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(managed) = crate::installer::path() {
        candidates.push(managed);
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            #[cfg(unix)]
            candidates.push(dir.join("opencode"));
            candidates.push(dir.join("opencode.exe"));
            candidates.push(dir.join("opencode.cmd"));
            candidates.push(dir.join("opencode.bat"));
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        let npm = PathBuf::from(&appdata).join("npm");
        candidates.push(npm.join("opencode.exe"));
        candidates.push(npm.join("opencode.cmd"));
        candidates.push(npm.join("opencode.bat"));
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        #[cfg(unix)]
        candidates.push(PathBuf::from(&home).join(".opencode/bin/opencode"));
        candidates.push(
            PathBuf::from(&home)
                .join(".opencode")
                .join("bin")
                .join("opencode.exe"),
        );
    }
    for cand in candidates {
        if cand.is_file() {
            let ext = cand
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext == "cmd" || ext == "bat" {
                // Killing npm's cmd shim leaves its authenticated server
                // holding the port. Supervise the CLI itself when available.
                #[cfg(windows)]
                if let Some(dir) = cand.parent() {
                    let exe = dir.join("node_modules/@opencode/cli/bin/opencode.exe");
                    if exe.is_file() {
                        return (exe.to_string_lossy().into_owned(), Vec::new());
                    }
                }
                return (
                    "cmd".to_string(),
                    vec!["/c".to_string(), cand.to_string_lossy().to_string()],
                );
            }
            return (cand.to_string_lossy().to_string(), Vec::new());
        }
    }
    ("opencode".to_string(), Vec::new())
}

/// Minimal standard-alphabet Base64 encoder (avoids a dependency for the
/// single Basic-auth use above).
fn base64_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64_encode;

    #[test]
    fn base64_matches_reference_vector() {
        assert_eq!(
            base64_encode(b"opencode:test-password-123"),
            "b3BlbmNvZGU6dGVzdC1wYXNzd29yZC0xMjM="
        );
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
    }
}
