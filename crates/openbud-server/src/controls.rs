use super::*;
use openbud_core::{installer, personal::Controls, workspace};
use serde_json::{json, Value};
type Reply = Result<Json<Value>, (StatusCode, String)>;

pub(super) async fn managed() -> Json<Value> {
    let path = installer::path();
    Json(
        json!({"version":installer::VERSION,"available":path.is_ok()&&std::env::var_os("OPENCODE_BIN").is_none(),"installed":path.is_ok_and(|p|p.is_file())}),
    )
}
pub(super) async fn install() -> Reply {
    installer::install().await.map_err(upstream_err)?;
    Ok(managed().await)
}
pub(super) async fn checkpoint(State(s): State<AppState>, Path(id): Path<String>) -> Reply {
    let request = s.engine.db.interrupted_request(&id).map_err(|_| {
        (
            StatusCode::NOT_FOUND,
            "No saved request for this run".into(),
        )
    })?;
    Ok(Json(json!({"request":request})))
}
fn agent(s: &AppState, id: &str) -> Result<Agent, (StatusCode, String)> {
    s.engine
        .db
        .get_agent(id)
        .map_err(internal_err)?
        .ok_or((StatusCode::NOT_FOUND, "Bud unavailable".into()))
}
pub(super) async fn read(State(s): State<AppState>, Path(id): Path<String>) -> Reply {
    let a = agent(&s, &id)?;
    let db = &s.engine.db;
    Ok(Json(
        json!({"watch":s.engine.watch(&id).map_err(internal_err)?,"routines":db.list_routines(Some(&id)).map_err(internal_err)?.iter().filter(|r|r.enabled).map(|r|json!({"id":r.id,"title":r.title})).collect::<Vec<_>>(),"workspace":s.engine.resolve_workspace(&a).await,"controls":db.controls(&id).map_err(internal_err)?,"preferences":db.preferences(&id).map_err(internal_err)?,"followups":db.followups(&id).map_err(internal_err)?}),
    ))
}
pub(super) async fn write(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Json(c): Json<Controls>,
) -> Reply {
    agent(&s, &id)?;
    s.engine
        .db
        .set_controls(&id, &c)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    read(State(s), Path(id)).await
}
#[derive(Deserialize)]
pub(super) struct Choice {
    action: String,
    key: String,
    routine: Option<String>,
}
pub(super) async fn choose(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Json(c): Json<Choice>,
) -> Reply {
    let db = &s.engine.db;
    if c.action == "watch" {
        s.engine
            .set_watch(&id, c.key, c.routine.unwrap_or_default())
            .await
    } else if c.action == "dismiss" {
        db.dismiss_followup(&id, &c.key)
    } else {
        db.decide(&id, &c.key, &c.action)
    }
    .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    read(State(s), Path(id)).await
}
#[derive(Deserialize)]
pub(super) struct Location {
    path: String,
}
pub(super) async fn files(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<Location>,
) -> Reply {
    let access = s.engine.db.controls(&id).map_err(internal_err)?.files;
    let a = agent(&s, &id)?;
    let root = s.engine.resolve_workspace(&a).await;
    tokio::task::spawn_blocking(move || {
        workspace::inspect(std::path::Path::new(&root), &q.path, &access)
    })
    .await
    .map_err(internal_err)?
    .map(Json)
    .map_err(|e| (StatusCode::FORBIDDEN, e.to_string()))
}
