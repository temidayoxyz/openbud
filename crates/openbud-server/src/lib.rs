mod controls;
use axum::{
    extract::{Path, Query, State},
    http::{header, Request, StatusCode, Uri},
    middleware::{self, Next},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post, put},
    Json, Router,
};
use futures::stream::Stream;
use openbud_core::{models::*, scheduler::spawn_scheduler, OpenBudEngine};
use rust_embed::Embed;
use serde::Deserialize;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};

#[derive(Embed)]
#[folder = "../../web/dist"]
struct WebAssets;

#[derive(Clone)]
pub struct AppState {
    pub engine: OpenBudEngine,
    pub api_token: String,
}

#[derive(Deserialize)]
struct AgentFilter {
    agent_id: Option<String>,
}

#[derive(Deserialize)]
struct RunFilter {
    agent_id: Option<String>,
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct ToggleBody {
    enabled: bool,
}

#[derive(Deserialize)]
struct KillSwitchBody {
    paused: bool,
}

#[derive(Deserialize)]
struct ApprovalBody {
    approved: bool,
}

#[derive(Deserialize)]
struct TaskBucketBody {
    bucket: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WriteMemoryBody {
    content: String,
    /// "agent" writes to the per-agent scope (requires agent_id);
    /// omitted/"user" writes the shared scope.
    scope: Option<String>,
    agent_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DreamBody {
    agent_id: Option<String>,
}

pub async fn start_server(
    data_dir: PathBuf,
    workspace_dir: PathBuf,
    http_port: u16,
    opencode_port: u16,
) -> anyhow::Result<(SocketAddr, OpenBudEngine)> {
    let addr = SocketAddr::from(([127, 0, 0, 1], http_port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let bound_addr = listener.local_addr()?;

    let engine = OpenBudEngine::init(data_dir.clone(), workspace_dir, opencode_port).await?;
    spawn_scheduler(engine.clone());

    // Per-launch API token: written to the data dir for local tooling and handed
    // to the embedded SPA via same-origin /api/bootstrap. Cross-origin browser
    // requests are rejected by require_same_origin before this is reachable.
    let api_token = uuid::Uuid::new_v4().to_string();
    if let Err(e) = std::fs::write(data_dir.join("api-token.txt"), &api_token) {
        tracing::warn!("Could not write API token file: {e}");
    }

    let state = AppState {
        engine: engine.clone(),
        api_token,
    };
    let app = build_router(state);

    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!("Axum server error: {}", e);
        }
    });

    Ok((bound_addr, engine))
}

pub fn build_router(state: AppState) -> Router {
    let api = Router::new()
        .route("/mcp", get(mcp_status))
        .route("/mcp/{id}", put(set_mcp))
        .route("/models", get(list_models))
        .route("/health", get(get_health))
        .route("/runtime/refresh", post(refresh_runtime))
        .route(
            "/runtime/managed",
            get(controls::managed).post(controls::install),
        )
        .route(
            "/agents/{id}/controls",
            get(controls::read)
                .put(controls::write)
                .post(controls::choose),
        )
        .route("/agents/{id}/files", get(controls::files))
        .route("/runs/{id}/checkpoint", get(controls::checkpoint))
        .route("/kill-switch", post(set_kill_switch))
        .route("/dream", post(trigger_dream))
        .route("/events", get(sse_events))
        .route("/agents", get(list_agents).post(create_agent))
        .route("/agents/{id}", put(edit_agent))
        .route("/agents/{id}/read", post(mark_agent_read))
        .route(
            "/agents/{id}/messages",
            get(list_messages).post(send_message),
        )
        .route("/goals", get(list_goals).post(create_goal))
        .route("/goals/{id}/progress", post(update_goal_progress))
        .route("/triggers/{id}/fire", post(fire_trigger))
        .route("/routines", get(list_routines).post(create_routine))
        .route("/routines/{id}/toggle", post(toggle_routine))
        .route("/routines/{id}/run", post(run_routine_now))
        .route("/tasks", get(list_tasks))
        .route("/tasks/{id}/bucket", post(update_task_bucket))
        .route("/approvals", get(list_approvals))
        .route("/questions/{id}", post(answer_question))
        .route("/approvals/{id}/resolve", post(resolve_approval))
        .route("/connectors", get(list_connectors))
        .route("/connectors/{id}/toggle", post(toggle_connector))
        .route("/memory", get(list_memory))
        .route("/memory/{name}", put(write_memory))
        .route("/audit", get(list_audit))
        .route("/runs", get(list_runs))
        .route("/runs/{id}/events", get(list_run_events))
        .route("/runs/{id}/cancel", post(cancel_run))
        .route("/bootstrap", get(get_bootstrap))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            require_api_token,
        ))
        .layer(middleware::from_fn(require_same_origin));

    Router::new()
        .nest("/api", api)
        .fallback(serve_spa)
        .with_state(state)
}

async fn get_bootstrap(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "token": state.api_token }))
}

/// Reject browser requests whose Origin is not this app (same-origin embedded
/// SPA, Tauri webview, or the Vite dev server on 5173 proxied to this API).
/// Non-browser clients send no Origin and are governed by the token check.
async fn require_same_origin(req: Request<axum::body::Body>, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok());
    if !host.is_some_and(|h| is_loopback_host(split_host_port(h).0)) {
        return (StatusCode::FORBIDDEN, "Loopback host required").into_response();
    }
    match req.headers().get(header::ORIGIN) {
        None => next.run(req).await,
        Some(origin) => {
            let host = req
                .headers()
                .get(header::HOST)
                .and_then(|h| h.to_str().ok());
            if origin_allowed(origin.to_str().unwrap_or(""), host) {
                next.run(req).await
            } else {
                (StatusCode::FORBIDDEN, "Cross-origin request rejected").into_response()
            }
        }
    }
}

fn origin_allowed(origin: &str, host: Option<&str>) -> bool {
    let authority = origin.split("://").nth(1).unwrap_or("");
    if authority.is_empty() {
        return false;
    }
    let (origin_host, origin_port) = split_host_port(authority);
    if !is_loopback_host(origin_host) {
        return false;
    }
    // Same authority as Host (embedded SPA/Tauri), or the Vite dev origin.
    matches!(host, Some(h) if h == authority) || origin_port == Some(5173)
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "[::1]" | "::1")
}

fn split_host_port(authority: &str) -> (&str, Option<u16>) {
    if let Some(rest) = authority.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let host = &authority[..end + 2];
            let port = authority[end + 2..]
                .strip_prefix(':')
                .and_then(|p| p.parse().ok());
            return (host, port);
        }
    }
    match authority.rsplit_once(':') {
        Some((h, p)) => match p.parse::<u16>() {
            Ok(port) => (h, Some(port)),
            Err(_) => (authority, None),
        },
        None => (authority, None),
    }
}

/// Every /api route except bootstrap requires the per-launch token, either as
/// the `x-openbud-token` header or (for the EventSource SSE stream, which
/// cannot set headers) as a `?token=` query parameter on /events only.
async fn require_api_token(
    State(state): State<AppState>,
    req: Request<axum::body::Body>,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    if path.ends_with("/bootstrap") {
        return next.run(req).await;
    }
    let mut provided: Option<&str> = req
        .headers()
        .get("x-openbud-token")
        .and_then(|v| v.to_str().ok());
    if provided.is_none() && path.ends_with("/events") {
        if let Some(q) = req.uri().query() {
            for pair in q.split('&') {
                if let Some(v) = pair.strip_prefix("token=") {
                    provided = Some(v);
                    break;
                }
            }
        }
    }
    if provided == Some(state.api_token.as_str()) {
        next.run(req).await
    } else {
        (StatusCode::UNAUTHORIZED, "Missing or invalid API token").into_response()
    }
}

type McpResponse = Result<Json<std::collections::BTreeMap<String, String>>, (StatusCode, String)>;
async fn mcp_status(
    State(state): State<AppState>,
    Query(filter): Query<AgentFilter>,
) -> McpResponse {
    state
        .engine
        .workspace_client(filter.agent_id.as_deref())
        .await
        .map_err(upstream_err)?
        .mcp_status()
        .await
        .map(Json)
        .map_err(upstream_err)
}

async fn set_mcp(
    State(state): State<AppState>,
    Query(filter): Query<AgentFilter>,
    Path(id): Path<String>,
    Json(body): Json<ToggleBody>,
) -> McpResponse {
    state
        .engine
        .workspace_client(filter.agent_id.as_deref())
        .await
        .map_err(upstream_err)?
        .set_mcp(&id, body.enabled)
        .await
        .map_err(upstream_err)?;
    mcp_status(State(state), Query(filter)).await
}

async fn list_models(
    State(state): State<AppState>,
) -> Result<Json<Vec<String>>, (StatusCode, String)> {
    state
        .engine
        .opencode
        .available_models()
        .await
        .map(Json)
        .map_err(upstream_err)
}

async fn get_health(State(state): State<AppState>) -> Json<RuntimeStatus> {
    Json(state.engine.runtime_status().await)
}

async fn refresh_runtime(State(state): State<AppState>) -> Json<RuntimeStatus> {
    Json(state.engine.refresh_runtime_status().await)
}

async fn set_kill_switch(
    State(state): State<AppState>,
    Json(body): Json<KillSwitchBody>,
) -> Result<Json<RuntimeStatus>, (StatusCode, String)> {
    state
        .engine
        .set_kill_switch(body.paused)
        .await
        .map(Json)
        .map_err(internal_err)
}

async fn trigger_dream(
    State(state): State<AppState>,
    body: Option<Json<DreamBody>>,
) -> Result<Json<MemoryFile>, (StatusCode, String)> {
    let agent_id = body
        .and_then(|b| b.0.agent_id)
        .or_else(|| {
            state
                .engine
                .db
                .list_agents()
                .ok()
                .and_then(|a| a.into_iter().next())
                .map(|a| a.id)
        })
        .ok_or((StatusCode::NOT_FOUND, "No agent to dream for".to_string()))?;
    state
        .engine
        .trigger_dream(&agent_id)
        .await
        .map(Json)
        .map_err(upstream_err)
}

async fn sse_events(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.engine.events.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(ev) => {
            let json = serde_json::to_string(&ev).unwrap_or_default();
            Some(Ok(Event::default().data(json)))
        }
        Err(_) => Some(Ok(Event::default().event("resync").data("lagged"))),
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn list_agents(
    State(state): State<AppState>,
) -> Result<Json<Vec<Agent>>, (StatusCode, String)> {
    state
        .engine
        .db
        .list_agents()
        .map(Json)
        .map_err(internal_err)
}

async fn validate_profile(
    state: &AppState,
    req: &CreateAgentRequest,
) -> Result<(), (StatusCode, String)> {
    if req.name.trim().is_empty() || req.role.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Enter a name and role".into()));
    }
    if let Some(path) = &req.workspace_path {
        let base = state.engine.runtime_status().await.workspace_dir;
        if !PathBuf::from(base).join(path).is_dir() {
            return Err((
                StatusCode::BAD_REQUEST,
                "Choose an existing workspace directory".into(),
            ));
        }
    }
    Ok(())
}

async fn edit_agent(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<CreateAgentRequest>,
) -> Result<Json<Agent>, (StatusCode, String)> {
    validate_profile(&state, &req).await?;
    let agent = state
        .engine
        .db
        .edit_agent(&id, req)
        .map_err(internal_err)?
        .ok_or_else(|| {
            (
                StatusCode::CONFLICT,
                "Bud unavailable or busy. Wait until its runs finish.".to_owned(),
            )
        })?;
    let _ = state
        .engine
        .events
        .send(ServerEvent::AgentUpdated(agent.clone()));
    Ok(Json(agent))
}

async fn create_agent(
    State(state): State<AppState>,
    Json(req): Json<CreateAgentRequest>,
) -> Result<Json<Agent>, (StatusCode, String)> {
    validate_profile(&state, &req).await?;
    let agent = state.engine.db.create_agent(req).map_err(internal_err)?;
    let _ = state
        .engine
        .events
        .send(ServerEvent::AgentUpdated(agent.clone()));
    Ok(Json(agent))
}

async fn mark_agent_read(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Option<Agent>>, (StatusCode, String)> {
    let agent = state.engine.db.mark_agent_read(&id).map_err(internal_err)?;
    if let Some(ref a) = agent {
        let _ = state
            .engine
            .events
            .send(ServerEvent::AgentUpdated(a.clone()));
    }
    Ok(Json(agent))
}

async fn list_messages(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Vec<Message>>, (StatusCode, String)> {
    state
        .engine
        .db
        .list_messages(&id)
        .map(Json)
        .map_err(internal_err)
}

async fn send_message(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<SendMessageRequest>,
) -> Result<Json<Message>, (StatusCode, String)> {
    state
        .engine
        .send_message(&id, req)
        .await
        .map(Json)
        .map_err(upstream_err)
}

async fn list_goals(
    State(state): State<AppState>,
    Query(q): Query<AgentFilter>,
) -> Result<Json<Vec<Goal>>, (StatusCode, String)> {
    state
        .engine
        .db
        .list_goals(q.agent_id.as_deref())
        .map(Json)
        .map_err(internal_err)
}

async fn create_goal(
    State(state): State<AppState>,
    Json(req): Json<CreateGoalRequest>,
) -> Result<Json<Goal>, (StatusCode, String)> {
    state
        .engine
        .db
        .create_goal(req)
        .map(Json)
        .map_err(internal_err)
}

async fn list_routines(
    State(state): State<AppState>,
    Query(q): Query<AgentFilter>,
) -> Result<Json<Vec<Routine>>, (StatusCode, String)> {
    state
        .engine
        .db
        .list_routines(q.agent_id.as_deref())
        .map(Json)
        .map_err(internal_err)
}

async fn create_routine(
    State(state): State<AppState>,
    Json(req): Json<CreateRoutineRequest>,
) -> Result<Json<Routine>, (StatusCode, String)> {
    let routine = state
        .engine
        .db
        .create_routine(req)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let _ = state
        .engine
        .events
        .send(ServerEvent::RoutineUpdated(routine.clone()));
    Ok(Json(routine))
}

async fn toggle_routine(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ToggleBody>,
) -> Result<Json<Option<Routine>>, (StatusCode, String)> {
    let routine = state
        .engine
        .db
        .toggle_routine(&id, body.enabled)
        .map_err(internal_err)?;
    if let Some(ref r) = routine {
        let _ = state
            .engine
            .events
            .send(ServerEvent::RoutineUpdated(r.clone()));
    }
    Ok(Json(routine))
}

async fn run_routine_now(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Routine>, (StatusCode, String)> {
    state
        .engine
        .run_routine_now(&id)
        .await
        .map(Json)
        .map_err(upstream_err)
}

async fn list_tasks(
    State(state): State<AppState>,
) -> Result<Json<Vec<TaskItem>>, (StatusCode, String)> {
    state.engine.db.list_tasks().map(Json).map_err(internal_err)
}

async fn update_task_bucket(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<TaskBucketBody>,
) -> Result<Json<Option<TaskItem>>, (StatusCode, String)> {
    if !matches!(
        body.bucket.as_str(),
        "working" | "needs_input" | "ready_for_review" | "resolved"
    ) {
        return Err((StatusCode::BAD_REQUEST, "Unknown task bucket".into()));
    }
    let task = state
        .engine
        .db
        .resolve_task(&id, &body.bucket)
        .map_err(internal_err)?;
    if let Some(ref t) = task {
        let _ = state
            .engine
            .events
            .send(ServerEvent::TaskUpdated(t.clone()));
    }
    Ok(Json(task))
}

async fn list_approvals(
    State(state): State<AppState>,
) -> Result<Json<Vec<ApprovalRequest>>, (StatusCode, String)> {
    state
        .engine
        .db
        .list_approvals()
        .map(Json)
        .map_err(internal_err)
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum QuestionBody {
    Reply { answers: Vec<Vec<String>> },
    Reject { reject: bool },
}

async fn answer_question(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<QuestionBody>,
) -> Result<Json<ApprovalRequest>, (StatusCode, String)> {
    let answers = match body {
        QuestionBody::Reply { answers } => Some(answers),
        QuestionBody::Reject { reject: true } => None,
        _ => return Err((StatusCode::BAD_REQUEST, "Missing answers".into())),
    };
    state
        .engine
        .answer_question(&id, answers)
        .map(Json)
        .map_err(|err| (StatusCode::BAD_REQUEST, err.to_string()))
}

async fn resolve_approval(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ApprovalBody>,
) -> Result<Json<ApprovalRequest>, (StatusCode, String)> {
    state
        .engine
        .resolve_approval(&id, body.approved)
        .await
        .map(Json)
        .map_err(|err| (StatusCode::CONFLICT, err.to_string()))
}

async fn list_connectors(
    State(state): State<AppState>,
) -> Result<Json<Vec<Connector>>, (StatusCode, String)> {
    state
        .engine
        .db
        .list_connectors()
        .map(Json)
        .map_err(internal_err)
}

async fn toggle_connector(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ToggleBody>,
) -> Result<Json<Option<Connector>>, (StatusCode, String)> {
    state
        .engine
        .db
        .toggle_connector(&id, body.enabled)
        .map(Json)
        .map_err(internal_err)
}

async fn list_memory(
    State(state): State<AppState>,
    Query(q): Query<AgentFilter>,
) -> Result<Json<Vec<MemoryFile>>, (StatusCode, String)> {
    state
        .engine
        .memory
        .list_for(q.agent_id.as_deref())
        .map(Json)
        .map_err(internal_err)
}

async fn write_memory(
    State(state): State<AppState>,
    Path(name): Path<String>,
    Json(body): Json<WriteMemoryBody>,
) -> Result<Json<MemoryFile>, (StatusCode, String)> {
    let agent_scope: Option<&str> = match body.scope.as_deref() {
        Some("agent") => match body.agent_id.as_deref() {
            Some(id) => Some(id),
            None => {
                return Err((
                    StatusCode::BAD_REQUEST,
                    "agentId is required for agent-scoped memory".to_string(),
                ));
            }
        },
        Some("user") | None => None,
        _ => return Err((StatusCode::BAD_REQUEST, "Unknown memory scope".into())),
    };
    state
        .engine
        .memory
        .write(&name, &body.content, agent_scope)
        .map(Json)
        .map_err(internal_err)
}

async fn list_audit(
    State(state): State<AppState>,
) -> Result<Json<Vec<AuditLog>>, (StatusCode, String)> {
    state
        .engine
        .db
        .list_audit_logs(100)
        .map(Json)
        .map_err(internal_err)
}

async fn serve_spa(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let asset = if path.is_empty() {
        WebAssets::get("index.html")
    } else {
        WebAssets::get(path).or_else(|| WebAssets::get("index.html"))
    };

    match asset {
        Some(content) => {
            let mime = guess_mime(if path.is_empty() { "index.html" } else { path });
            ([(header::CONTENT_TYPE, mime)], content.data).into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            "OpenBud UI bundle not built yet. Run `pnpm build` inside `web/`.",
        )
            .into_response(),
    }
}

fn guess_mime(path: &str) -> &'static str {
    if path.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if path.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if path.ends_with(".svg") {
        "image/svg+xml"
    } else if path.ends_with(".webp") {
        "image/webp"
    } else if path.ends_with(".woff2") {
        "font/woff2"
    } else if path.ends_with(".png") {
        "image/png"
    } else if path.ends_with(".json") {
        "application/json"
    } else {
        "application/octet-stream"
    }
}

async fn update_goal_progress(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateGoalProgressRequest>,
) -> Result<Json<Option<Goal>>, (StatusCode, String)> {
    let goal = state
        .engine
        .db
        .update_goal_progress(&id, body.progress, body.status.as_deref())
        .map_err(internal_err)?;
    if let Some(ref g) = goal {
        if let Ok(audit) = state.engine.db.add_audit(
            Some(&g.agent_id),
            "goal_progress",
            &format!("Goal '{}' progress set to {}%", g.title, g.progress),
            None,
        ) {
            let _ = state.engine.events.send(ServerEvent::AuditLogged(audit));
        }
    }
    Ok(Json(goal))
}

async fn fire_trigger(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Routine>, (StatusCode, String)> {
    state
        .engine
        .fire_routine_trigger(&id)
        .await
        .map(Json)
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("already has an active run") {
                (StatusCode::CONFLICT, msg)
            } else {
                upstream_err(e)
            }
        })
}

async fn list_runs(
    State(state): State<AppState>,
    Query(q): Query<RunFilter>,
) -> Result<Json<Vec<Run>>, (StatusCode, String)> {
    state
        .engine
        .db
        .list_runs(q.agent_id.as_deref(), q.limit.unwrap_or(50))
        .map(Json)
        .map_err(internal_err)
}

async fn list_run_events(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Vec<RunEvent>>, (StatusCode, String)> {
    state
        .engine
        .db
        .list_run_events(&id)
        .map(Json)
        .map_err(internal_err)
}

async fn cancel_run(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Option<Run>>, (StatusCode, String)> {
    state
        .engine
        .cancel_run(&id)
        .await
        .map(Json)
        .map_err(internal_err)
}

fn internal_err<E: std::fmt::Display>(e: E) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

/// Agent-execution failures (OpenCode unreachable, prompt failed) surface as
/// 502 so clients can distinguish "the agent could not run" from server bugs.
fn upstream_err<E: std::fmt::Display>(e: E) -> (StatusCode, String) {
    (StatusCode::BAD_GATEWAY, e.to_string())
}

#[cfg(test)]
mod tests {
    use super::origin_allowed;

    #[test]
    fn same_origin_embedded_spa_allowed() {
        assert!(origin_allowed(
            "http://127.0.0.1:4098",
            Some("127.0.0.1:4098")
        ));
        assert!(origin_allowed(
            "http://localhost:4098",
            Some("localhost:4098")
        ));
    }

    #[test]
    fn vite_dev_origin_allowed() {
        assert!(origin_allowed(
            "http://127.0.0.1:5173",
            Some("127.0.0.1:4098")
        ));
    }

    #[test]
    fn foreign_origin_rejected() {
        assert!(!origin_allowed(
            "https://evil.example.com",
            Some("127.0.0.1:4098")
        ));
        assert!(!origin_allowed(
            "http://127.0.0.1.evil.com:4098",
            Some("127.0.0.1.evil.com:4098")
        ));
        assert!(!origin_allowed("", Some("127.0.0.1:4098")));
        assert!(!origin_allowed("null", Some("127.0.0.1:4098")));
    }

    #[test]
    fn loopback_other_port_rejected_unless_dev() {
        assert!(!origin_allowed(
            "http://127.0.0.1:9999",
            Some("127.0.0.1:4098")
        ));
    }
}
