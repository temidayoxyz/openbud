use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode, Uri},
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
use tower_http::cors::CorsLayer;

#[derive(Embed)]
#[folder = "../../web/dist"]
struct WebAssets;

#[derive(Clone)]
pub struct AppState {
    pub engine: OpenBudEngine,
}

#[derive(Deserialize)]
struct AgentFilter {
    agent_id: Option<String>,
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
struct WriteMemoryBody {
    content: String,
}

pub async fn start_server(
    data_dir: PathBuf,
    workspace_dir: PathBuf,
    http_port: u16,
    opencode_port: u16,
) -> anyhow::Result<(SocketAddr, OpenBudEngine)> {
    let engine = OpenBudEngine::init(data_dir, workspace_dir, opencode_port).await?;
    spawn_scheduler(engine.clone());

    let state = AppState {
        engine: engine.clone(),
    };
    let app = build_router(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], http_port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let bound_addr = listener.local_addr()?;

    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!("Axum server error: {}", e);
        }
    });

    Ok((bound_addr, engine))
}

pub fn build_router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(get_health))
        .route("/runtime/refresh", post(refresh_runtime))
        .route("/kill-switch", post(set_kill_switch))
        .route("/dream", post(trigger_dream))
        .route("/events", get(sse_events))
        .route("/agents", get(list_agents).post(create_agent))
        .route("/agents/{id}/read", post(mark_agent_read))
        .route(
            "/agents/{id}/messages",
            get(list_messages).post(send_message),
        )
        .route("/goals", get(list_goals).post(create_goal))
        .route("/routines", get(list_routines).post(create_routine))
        .route("/routines/{id}/toggle", post(toggle_routine))
        .route("/routines/{id}/run", post(run_routine_now))
        .route("/tasks", get(list_tasks))
        .route("/tasks/{id}/bucket", post(update_task_bucket))
        .route("/approvals", get(list_approvals))
        .route("/approvals/{id}/resolve", post(resolve_approval))
        .route("/connectors", get(list_connectors))
        .route("/connectors/{id}/toggle", post(toggle_connector))
        .route("/memory", get(list_memory))
        .route("/memory/{name}", put(write_memory))
        .route("/audit", get(list_audit));

    Router::new()
        .nest("/api", api)
        .fallback(serve_spa)
        .layer(CorsLayer::permissive())
        .with_state(state)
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
) -> Result<Json<MemoryFile>, (StatusCode, String)> {
    state
        .engine
        .trigger_dream()
        .await
        .map(Json)
        .map_err(internal_err)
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
        Err(_) => None,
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

async fn create_agent(
    State(state): State<AppState>,
    Json(req): Json<CreateAgentRequest>,
) -> Result<Json<Agent>, (StatusCode, String)> {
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
    let routine = state.engine.db.create_routine(req).map_err(internal_err)?;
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
        .map_err(internal_err)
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
) -> Result<Json<Vec<MemoryFile>>, (StatusCode, String)> {
    state.engine.memory.list().map(Json).map_err(internal_err)
}

async fn write_memory(
    State(state): State<AppState>,
    Path(name): Path<String>,
    Json(body): Json<WriteMemoryBody>,
) -> Result<Json<MemoryFile>, (StatusCode, String)> {
    state
        .engine
        .memory
        .write(&name, &body.content)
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
    } else if path.ends_with(".png") {
        "image/png"
    } else if path.ends_with(".json") {
        "application/json"
    } else {
        "application/octet-stream"
    }
}

fn internal_err<E: std::fmt::Display>(e: E) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

/// Agent-execution failures (OpenCode unreachable, prompt failed) surface as
/// 502 so clients can distinguish "the agent could not run" from server bugs.
fn upstream_err<E: std::fmt::Display>(e: E) -> (StatusCode, String) {
    (StatusCode::BAD_GATEWAY, e.to_string())
}
