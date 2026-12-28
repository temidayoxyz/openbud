//! Hermetic end-to-end tests for the streaming run executor against a fake
//! OpenCode v2 server (loopback TCP, no real `opencode` process spawned).
//!
//! Covers: permission interruption pausing a run until the user decides and
//! the decision being delivered to the server; execution failure surfacing
//! truthfully (no fabricated assistant reply, run marked failed, audit entry).

use openbud_core::{
    models::{CreateRoutineRequest, SendMessageRequest},
    OpenBudEngine,
};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    PermissionFlow,
    FailExecution,
    DreamFlow,
    GoalProgressFlow,
}

#[derive(Clone)]
struct FakeState {
    mode: Mode,
    events_writer: Arc<Mutex<Option<tokio::net::tcp::OwnedWriteHalf>>>,
    decision: Arc<Mutex<Option<String>>>,
}

async fn start_fake(mode: Mode) -> (u16, FakeState) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let state = FakeState {
        mode,
        events_writer: Arc::new(Mutex::new(None)),
        decision: Arc::new(Mutex::new(None)),
    };
    let accept_state = state.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let s = accept_state.clone();
            tokio::spawn(async move {
                handle_conn(stream, s).await;
            });
        }
    });
    (port, state)
}

fn header_end(data: &[u8]) -> Option<usize> {
    data.windows(4).position(|w| w == b"\r\n\r\n")
}

async fn read_request(stream: &mut TcpStream) -> Option<(String, String, String)> {
    let mut buf = [0u8; 8192];
    let mut data: Vec<u8> = Vec::new();
    loop {
        let n = stream.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        data.extend_from_slice(&buf[..n]);
        if let Some(pos) = header_end(&data) {
            let header_text = String::from_utf8_lossy(&data[..pos]).to_lowercase();
            let clen: usize = header_text
                .lines()
                .find_map(|l| {
                    l.strip_prefix("content-length:")
                        .and_then(|v| v.trim().parse().ok())
                })
                .unwrap_or(0);
            if data.len() >= pos + 4 + clen {
                let text = String::from_utf8_lossy(&data).to_string();
                let first = text.lines().next().unwrap_or("").to_string();
                let mut parts = first.split_whitespace();
                let method = parts.next().unwrap_or("").to_string();
                let path = parts.next().unwrap_or("").to_string();
                let body = String::from_utf8_lossy(&data[pos + 4..pos + 4 + clen]).to_string();
                return Some((method, path, body));
            }
            if data.len() > 1_000_000 {
                return None;
            }
        }
    }
}

async fn respond(stream: &mut TcpStream, status: u16, body: &str) {
    let reason = if status == 200 { "OK" } else { "Not Found" };
    let msg = format!(
        "HTTP/1.1 {status} {reason}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(msg.as_bytes()).await;
    let _ = stream.flush().await;
}

async fn send_event(state: &FakeState, event_type: &str, data: serde_json::Value) {
    // Wait (briefly) for the event subscription to be registered.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        {
            let mut guard = state.events_writer.lock().await;
            if let Some(writer) = guard.as_mut() {
                let frame = format!("data: {}\n\n", json!({ "type": event_type, "data": data }));
                let _ = writer.write_all(frame.as_bytes()).await;
                let _ = writer.flush().await;
                return;
            }
        }
        assert!(Instant::now() < deadline, "no event subscriber registered");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn emit_sequence(state: FakeState) {
    let sid = "sess-fake-1";
    match state.mode {
        Mode::FailExecution => {
            send_event(
                &state,
                "session.execution.failed",
                json!({ "sessionID": sid, "error": { "message": "boom: upstream exploded" } }),
            )
            .await;
        }
        Mode::DreamFlow => {
            send_event(
                &state,
                "session.next.step.ended",
                json!({"sessionID":sid,"finish":"tool-calls"}),
            )
            .await;
            send_event(
                &state,
                "session.next.text.delta",
                json!({"delta":"UNSCOPED"}),
            )
            .await;
            send_event(
                &state,
                "session.next.text.delta",
                json!({ "sessionID": sid, "textID": "txt_1", "delta": "- Prefers concise, direct answers\n- Building OpenBud persistent memory" }),
            )
            .await;
            send_event(
                &state,
                "session.next.step.ended",
                json!({ "sessionID": sid, "finish":"stop" }),
            )
            .await;
        }
        Mode::GoalProgressFlow => {
            send_event(
                &state,
                "session.next.text.delta",
                json!({ "sessionID": sid, "textID": "txt_1", "delta": "Status update:\nMaintain zero failing tests across local repos — progress 85%." }),
            )
            .await;
            send_event(
                &state,
                "session.next.step.ended",
                json!({ "sessionID": sid, "finish":"stop" }),
            )
            .await;
        }
        Mode::PermissionFlow => {
            send_event(
                &state,
                "session.next.text.delta",
                json!({ "sessionID": sid, "textID": "txt_1", "delta": "Hello " }),
            )
            .await;
            send_event(
                &state,
                "session.next.text.delta",
                json!({ "sessionID": sid, "textID": "txt_1", "delta": "world" }),
            )
            .await;
            send_event(
                &state,
                "permission.asked",
                json!({
                    "sessionID": sid,
                    "request": { "id": "perm-1", "permission": "bash", "patterns": ["cargo test"] }
                }),
            )
            .await;
            // Park until the test user decision is delivered.
            let deadline = Instant::now() + Duration::from_secs(15);
            loop {
                if state.decision.lock().await.is_some() {
                    break;
                }
                assert!(Instant::now() < deadline, "test never delivered a decision");
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            send_event(
                &state,
                "session.next.text.delta",
                json!({ "sessionID": sid, "textID": "txt_1", "delta": " done" }),
            )
            .await;
            send_event(&state, "session.idle", json!({ "sessionID": sid })).await;
        }
    }
}

async fn handle_conn(mut stream: TcpStream, state: FakeState) {
    let Some((method, path, body)) = read_request(&mut stream).await else {
        return;
    };
    let route = path.split('?').next().unwrap_or("").to_string();

    if route == "/api/event" {
        let headers =
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncache-control: no-cache\r\n\r\n";
        if stream.write_all(headers.as_bytes()).await.is_err() {
            return;
        }
        let _ = stream.flush().await;
        let (mut reader, writer) = stream.into_split();
        *state.events_writer.lock().await = Some(writer);
        let mut buf = [0u8; 1024];
        loop {
            match reader.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
        }
        return;
    }

    if route == "/api/model" {
        respond(
            &mut stream,
            200,
            r#"{"data":[{"providerID":"test","id":"smoke"}]}"#,
        )
        .await;
        return;
    }
    if route.ends_with("/model") && method == "POST" {
        respond(&mut stream, 200, "{}").await;
        return;
    }
    if route == "/api/info" {
        respond(
            &mut stream,
            200,
            &json!({ "version": "fake-2.5.1" }).to_string(),
        )
        .await;
        return;
    }
    if route == "/api/session" && method == "POST" {
        respond(
            &mut stream,
            200,
            &json!({ "id": "sess-fake-1" }).to_string(),
        )
        .await;
        return;
    }
    if route.ends_with("/prompt") && method == "POST" {
        let payload: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert!(payload["prompt"]["text"].is_string());
        respond(&mut stream, 200, "{}").await;
        let s = state.clone();
        tokio::spawn(async move {
            emit_sequence(s).await;
        });
        return;
    }
    if route.contains("/permission/") && route.ends_with("/reply") && method == "POST" {
        let decision = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| {
                v.get("reply")
                    .and_then(|d| d.as_str())
                    .map(|s| s.to_string())
            });
        *state.decision.lock().await = decision;
        respond(&mut stream, 200, "{}").await;
        return;
    }
    if route.ends_with("/interrupt") && method == "POST" {
        respond(&mut stream, 200, "{}").await;
        return;
    }
    respond(&mut stream, 404, "{}").await;
}

async fn wait_until(mut check: impl FnMut() -> bool, timeout_secs: u64, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    loop {
        if check() {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn permission_flow_pauses_resumes_and_completes() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (port, fake) = start_fake(Mode::PermissionFlow).await;
    let engine = test_engine(tmp.path(), port).await;

    let user = engine
        .send_message(
            "chief-of-staff",
            SendMessageRequest {
                content: "Please run the test suite".to_string(),
                steering_mode: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(user.role, "user");

    // Run reaches the permission pause and surfaces an approval.
    wait_until(
        || {
            engine
                .db
                .list_runs(Some("chief-of-staff"), 5)
                .map(|runs| {
                    runs.first()
                        .map(|r| r.status == "waiting_approval")
                        .unwrap_or(false)
                })
                .unwrap_or(false)
        },
        10,
        "run to reach waiting_approval",
    )
    .await;

    let approvals = engine.db.list_approvals().unwrap();
    // The seed data carries its own pending approval; ours is the live one
    // bound to the fake server's permission request.
    let pending: Vec<_> = approvals
        .iter()
        .filter(|a| {
            a.status == "pending"
                && a.payload
                    .get("permission_request_id")
                    .and_then(|v| v.as_str())
                    == Some("perm-1")
        })
        .collect();
    assert_eq!(
        pending.len(),
        1,
        "expected exactly one live pending approval"
    );
    assert_eq!(
        pending[0]
            .payload
            .get("permission_request_id")
            .and_then(|v| v.as_str()),
        Some("perm-1")
    );
    assert!(pending[0].title.contains("bash"));

    // Chat surface shows the approval card.
    let messages = engine.db.list_messages("chief-of-staff").unwrap();
    assert!(
        messages
            .iter()
            .any(|m| m.card_type.as_deref() == Some("approval")),
        "approval card message should exist"
    );

    // Approve: the decision must actually be delivered to the server.
    engine.resolve_approval(&pending[0].id, true).await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if fake.decision.lock().await.as_deref() == Some("once") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "decision never delivered to fake server"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // Run completes with the assembled streamed text.
    wait_until(
        || {
            engine
                .db
                .list_runs(Some("chief-of-staff"), 5)
                .map(|runs| {
                    runs.first()
                        .map(|r| r.status == "succeeded")
                        .unwrap_or(false)
                })
                .unwrap_or(false)
        },
        10,
        "run to succeed",
    )
    .await;

    let messages = engine.db.list_messages("chief-of-staff").unwrap();
    assert!(
        messages
            .iter()
            .any(|m| m.role == "assistant" && m.content.contains("Hello world done")),
        "assistant reply should contain streamed text, got: {:?}",
        messages.iter().map(|m| &m.content).collect::<Vec<_>>()
    );
    let agent = engine.db.get_agent("chief-of-staff").unwrap().unwrap();
    assert_eq!(agent.opencode_session_id.as_deref(), Some("sess-fake-1"));
    let runs = engine.db.list_runs(Some("chief-of-staff"), 5).unwrap();
    let events = engine.db.list_run_events(&runs[0].id).unwrap();
    assert!(events.iter().any(|e| e.kind == "text"));
    assert!(events.iter().any(|e| e.kind == "permission"));
}

#[tokio::test]
async fn execution_failure_is_truthful() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (port, _fake) = start_fake(Mode::FailExecution).await;
    let engine = test_engine(tmp.path(), port).await;

    engine
        .send_message(
            "chief-of-staff",
            SendMessageRequest {
                content: "Do something that will fail".to_string(),
                steering_mode: None,
            },
        )
        .await
        .unwrap();

    wait_until(
        || {
            engine
                .db
                .list_runs(Some("chief-of-staff"), 5)
                .map(|runs| runs.first().map(|r| r.status == "failed").unwrap_or(false))
                .unwrap_or(false)
        },
        10,
        "run to fail",
    )
    .await;

    let runs = engine.db.list_runs(Some("chief-of-staff"), 5).unwrap();
    let err = runs[0].error.clone().unwrap_or_default();
    assert!(
        err.contains("boom"),
        "run error should carry server message: {err}"
    );

    let messages = engine.db.list_messages("chief-of-staff").unwrap();
    assert!(
        messages
            .iter()
            .any(|m| m.role == "system" && m.card_type.as_deref() == Some("error")),
        "a truthful system error card should exist"
    );
    assert!(
        !messages.iter().any(|m| m.content.contains("Got it")),
        "no fabricated fallback reply may appear"
    );
    let audit = engine.db.list_audit_logs(50).unwrap();
    assert!(
        audit.iter().any(|a| a.event_type == "turn_failed"),
        "failure must be audited as turn_failed"
    );
    let agent = engine.db.get_agent("chief-of-staff").unwrap().unwrap();
    assert_eq!(agent.status, "idle");
}

#[tokio::test]
async fn dreaming_consolidates_into_agent_scope() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (port, _fake) = start_fake(Mode::DreamFlow).await;
    let engine = test_engine(tmp.path(), port).await;
    engine
        .db
        .add_message(
            "chief-of-staff",
            "user",
            "I prefer concise answers and I am building OpenBud memory.",
            None,
            None,
        )
        .unwrap();
    engine
        .db
        .add_message(
            "chief-of-staff",
            "assistant",
            "Noted — concise it is.",
            None,
            None,
        )
        .unwrap();

    let file = engine.trigger_dream("chief-of-staff").await.unwrap();
    assert_eq!(file.scope, "agent");
    assert_eq!(file.agent_id.as_deref(), Some("chief-of-staff"));
    assert!(
        file.content.contains("Prefers concise"),
        "learnings should contain consolidated fact: {}",
        file.content
    );

    let agent_files = engine.memory.list_for(Some("chief-of-staff")).unwrap();
    assert!(agent_files
        .iter()
        .any(|f| f.name == "learnings.md" && f.content.contains("Prefers concise")));
    let user_files = engine.memory.list_for(None).unwrap();
    assert!(
        user_files
            .iter()
            .all(|f| !f.content.contains("Prefers concise")),
        "shared user scope must stay untouched by agent dreaming"
    );

    let audit = engine.db.list_audit_logs(10).unwrap();
    assert!(audit.iter().any(|a| a.event_type == "memory_dream"));
}

fn parse_ts(s: &str) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(s)
        .unwrap()
        .with_timezone(&chrono::Utc)
}

fn make_routine(engine: &OpenBudEngine, agent_id: &str, title: &str) -> String {
    engine
        .db
        .create_routine(CreateRoutineRequest {
            agent_id: agent_id.to_string(),
            title: title.to_string(),
            schedule_label: "Every 1 hour".to_string(),
            interval_seconds: 3600,
            prompt: "Do the work and report status.".to_string(),
            schedule_kind: None,
            schedule_time: None,
            timezone: None,
        })
        .unwrap()
        .id
}

fn latest_run(engine: &OpenBudEngine, agent_id: &str) -> openbud_core::models::Run {
    engine
        .db
        .list_runs(Some(agent_id), 10)
        .unwrap()
        .into_iter()
        .next()
        .unwrap()
}

#[tokio::test]
async fn routine_success_advances_schedule_and_updates_goal() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (port, _fake) = start_fake(Mode::GoalProgressFlow).await;
    let engine = test_engine(tmp.path(), port).await;
    engine
        .db
        .create_goal(openbud_core::models::CreateGoalRequest {
            agent_id: "code-watcher".into(),
            title: "Maintain zero failing tests across local repos".into(),
            target_metric: "100% passing checks".into(),
        })
        .unwrap();
    let routine_id = make_routine(&engine, "code-watcher", "Daily test sweep");
    let before = engine.db.get_routine(&routine_id).unwrap().unwrap();
    assert_eq!(before.attempts, 0);

    engine.run_routine_now(&routine_id).await.unwrap();
    wait_until(
        || latest_run(&engine, "code-watcher").status == "succeeded",
        10,
        "routine run to succeed",
    )
    .await;

    let run = latest_run(&engine, "code-watcher");
    assert_eq!(run.kind, "routine");
    assert!(
        engine
            .db
            .get_agent("code-watcher")
            .unwrap()
            .unwrap()
            .opencode_session_id
            .is_none(),
        "routine session must not replace chat"
    );
    let after = engine.db.get_routine(&routine_id).unwrap().unwrap();
    assert_eq!(after.attempts, 0);
    assert!(after.last_error.is_none());
    assert!(
        after.next_run_at > before.next_run_at,
        "schedule must advance"
    );

    let goals = engine.db.list_goals(Some("code-watcher")).unwrap();
    let goal = goals
        .iter()
        .find(|g| g.title.contains("zero failing tests"))
        .unwrap();
    assert_eq!(
        goal.progress, 85,
        "goal progress scanned from routine reply"
    );
    let audit = engine.db.list_audit_logs(20).unwrap();
    assert!(audit.iter().any(|a| a.event_type == "goal_progress"));
}

#[tokio::test]
async fn routine_failure_backs_off_then_resets() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (port, _fake) = start_fake(Mode::FailExecution).await;
    let engine = test_engine(tmp.path(), port).await;
    let routine_id = make_routine(&engine, "inbox-triage", "Failing sweep");

    for expected_attempts in [1i64, 2] {
        engine.run_routine_now(&routine_id).await.unwrap();
        wait_until(
            || latest_run(&engine, "inbox-triage").status == "failed",
            10,
            "routine run to fail",
        )
        .await;
        let r = engine.db.get_routine(&routine_id).unwrap().unwrap();
        assert_eq!(r.attempts, expected_attempts);
        assert!(r.last_error.as_deref().unwrap_or("").contains("boom"));
        let until_next = (parse_ts(&r.next_run_at) - chrono::Utc::now()).num_seconds();
        assert!(
            (30..=180).contains(&until_next),
            "backoff next run should be ~60-120s out, got {until_next}s"
        );
    }

    // Third failure exhausts retries: attempts reset, next scheduled slot.
    engine.run_routine_now(&routine_id).await.unwrap();
    wait_until(
        || {
            let r = engine.db.get_routine(&routine_id).unwrap().unwrap();
            r.attempts == 0 && r.last_error.is_some()
        },
        10,
        "attempts reset after exhaustion",
    )
    .await;
    let r = engine.db.get_routine(&routine_id).unwrap().unwrap();
    let until_next = (parse_ts(&r.next_run_at) - chrono::Utc::now()).num_seconds();
    assert!(
        (3500..=3700).contains(&until_next),
        "after exhaustion next run should be the next hourly slot, got {until_next}s"
    );
}

#[tokio::test]
async fn overlap_rejected_and_trigger_preserves_schedule() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (port, _fake) = start_fake(Mode::PermissionFlow).await;
    let engine = test_engine(tmp.path(), port).await;
    let routine_id = make_routine(&engine, "research-muse", "Weekly digest");

    engine.run_routine_now(&routine_id).await.unwrap();
    wait_until(
        || latest_run(&engine, "research-muse").status == "waiting_approval",
        10,
        "routine run to wait for approval",
    )
    .await;

    let err = engine.run_routine_now(&routine_id).await.unwrap_err();
    assert!(
        err.to_string().contains("already has an active run"),
        "got: {err}"
    );

    let live_pending = |engine: &OpenBudEngine| {
        engine
            .db
            .list_approvals()
            .unwrap()
            .into_iter()
            .find(|a| {
                a.status == "pending"
                    && a.payload
                        .get("permission_request_id")
                        .and_then(|v| v.as_str())
                        == Some("perm-1")
                    && a.agent_id == "research-muse"
            })
            .expect("live pending approval")
            .id
    };
    let first = live_pending(&engine);
    engine.resolve_approval(&first, true).await.unwrap();
    wait_until(
        || latest_run(&engine, "research-muse").status == "succeeded",
        10,
        "routine run to succeed after approval",
    )
    .await;
    let scheduled_next = engine
        .db
        .get_routine(&routine_id)
        .unwrap()
        .unwrap()
        .next_run_at;

    engine.fire_routine_trigger(&routine_id).await.unwrap();
    wait_until(
        || latest_run(&engine, "research-muse").status == "waiting_approval",
        10,
        "trigger run to wait for approval",
    )
    .await;
    let second = live_pending(&engine);
    engine.resolve_approval(&second, true).await.unwrap();
    wait_until(
        || {
            let r = latest_run(&engine, "research-muse");
            r.kind == "trigger" && r.status == "succeeded"
        },
        10,
        "trigger run to succeed",
    )
    .await;
    let after = engine.db.get_routine(&routine_id).unwrap().unwrap();
    assert_eq!(
        after.next_run_at, scheduled_next,
        "trigger runs must not perturb the schedule"
    );
}

async fn test_engine(path: &std::path::Path, port: u16) -> OpenBudEngine {
    let engine = OpenBudEngine::init(path.join("data"), path.to_path_buf(), port)
        .await
        .unwrap();
    rusqlite::Connection::open(path.join("data/openbud.db"))
        .unwrap()
        .execute_batch(include_str!("agents.sql"))
        .unwrap();
    engine
}

#[tokio::test]
async fn prompt_negotiates_once_per_server_and_handles_runtime_replacement() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = openbud_core::opencode::OpenCodeClient::new(
        format!("http://{}", listener.local_addr().unwrap()),
        false,
    );
    let server = tokio::spawn(async move {
        for (text, flat, missing) in [
            ("hello", false, Some("text")),
            ("hello", true, None),
            ("follow-up", true, None),
            ("downgrade", true, Some("prompt")),
            ("downgrade", false, None),
        ] {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (_, path, body) = read_request(&mut socket).await.unwrap();
            assert_eq!(path, "/api/session/ola/prompt");
            let expected = if flat {
                json!({"text":text})
            } else {
                json!({"prompt":{"text":text}})
            };
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&body).unwrap(),
                expected
            );
            if let Some(key) = missing {
                let rejection = json!({"_tag":"InvalidRequestError","kind":"Payload",
                    "message":format!("Missing key\n  at [\"{key}\"]")});
                respond(&mut socket, 400, &rejection.to_string()).await;
            } else {
                respond(&mut socket, 200, "{}").await;
            }
        }
    });
    for text in ["hello", "follow-up", "downgrade"] {
        client.prompt_async("ola", text).await.unwrap();
    }
    server.await.unwrap();
}

#[tokio::test]
async fn unrelated_bad_request_is_private_and_never_replayed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = openbud_core::opencode::OpenCodeClient::new(
        format!("http://{}", listener.local_addr().unwrap()),
        false,
    );
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        read_request(&mut socket).await.unwrap();
        respond(
            &mut socket,
            400,
            r#"{"_tag":"InvalidRequestError","kind":"Payload","message":"private prompt"}"#,
        )
        .await;
        // Drop the listener. A replay would fail with a transport error instead of the 400.
    });
    let error = client
        .prompt_async("ola", "private prompt")
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("400 Bad Request"), "{error}");
    assert!(!error.contains("private prompt"));
    server.await.unwrap();
}
