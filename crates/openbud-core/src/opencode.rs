use anyhow::{anyhow, Result};
use reqwest::Client;
use serde_json::{json, Value};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing::{info, warn};

#[derive(Clone)]
pub struct OpenCodeClient {
    base_url: String,
    http: Client,
    child: Arc<Mutex<Option<Child>>>,
    allow_spawn: bool,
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
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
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
                    .current_dir(workspace_dir)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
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
            format!("{}/global/health", self.base_url),
            format!("{}/session", self.base_url),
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

    pub async fn create_session(&self, title: &str) -> Result<String> {
        let url = format!("{}/session", self.base_url);
        let resp = self
            .http
            .post(&url)
            .json(&json!({ "title": title }))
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

    pub async fn send_prompt(&self, session_id: &str, prompt: &str) -> Result<String> {
        let url = format!("{}/session/{}/message", self.base_url, session_id);
        let resp = self
            .http
            .post(&url)
            .json(&json!({
                "parts": [{ "type": "text", "text": prompt }]
            }))
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(anyhow!("OpenCode send_prompt returned {}", resp.status()));
        }

        let body: Value = resp.json().await?;
        if let Some(text) = extract_text_from_opencode_response(&body) {
            return Ok(text);
        }
        Ok(serde_json::to_string_pretty(&body)?)
    }

    pub fn shutdown(&self) {
        let mut guard = self.child.lock().unwrap();
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for OpenCodeClient {
    fn drop(&mut self) {
        if Arc::strong_count(&self.child) == 1 {
            self.shutdown();
        }
    }
}

fn extract_text_from_opencode_response(body: &Value) -> Option<String> {
    if let Some(parts) = body.get("parts").and_then(|p| p.as_array()) {
        let texts: Vec<&str> = parts
            .iter()
            .filter_map(|part| {
                if part.get("type").and_then(|t| t.as_str()) == Some("text") {
                    part.get("text").and_then(|t| t.as_str())
                } else {
                    None
                }
            })
            .collect();
        if !texts.is_empty() {
            return Some(texts.join("\n"));
        }
    }
    if let Some(text) = body.get("text").and_then(|t| t.as_str()) {
        return Some(text.to_string());
    }
    None
}
