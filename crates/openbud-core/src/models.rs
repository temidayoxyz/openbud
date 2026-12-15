use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub role: String,
    pub avatar_emoji: String,
    pub avatar_color: String,
    pub system_prompt: String,
    pub workspace_path: String,
    /// Optional pinned model as "providerID/model-id" (provider defaults to "opencode").
    pub model: Option<String>,
    pub opencode_session_id: Option<String>,
    pub status: String, // "idle" | "working" | "needs_input" | "paused"
    pub unread_count: i64,
    pub last_message_preview: String,
    pub last_active_at: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAgentRequest {
    pub name: String,
    pub role: String,
    pub avatar_emoji: Option<String>,
    pub avatar_color: Option<String>,
    pub system_prompt: Option<String>,
    pub workspace_path: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub agent_id: String,
    pub role: String, // "user" | "assistant" | "system"
    pub content: String,
    pub card_type: Option<String>, // "approval" | "digest" | "artifact" | "routine"
    pub card_payload: Option<serde_json::Value>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendMessageRequest {
    pub content: String,
    pub steering_mode: Option<String>, // "enqueue" | "steer" | "interrupt"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub id: String,
    pub agent_id: String,
    pub title: String,
    pub target_metric: String,
    pub status: String, // "active" | "paused" | "achieved"
    pub progress: i64,  // 0..100
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGoalRequest {
    pub agent_id: String,
    pub title: String,
    pub target_metric: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Routine {
    pub id: String,
    pub agent_id: String,
    pub title: String,
    pub schedule_label: String,
    pub interval_seconds: i64,
    pub prompt: String,
    pub enabled: bool,
    pub last_run_at: Option<String>,
    pub next_run_at: String,
    pub created_at: String,
    /// "interval" (every interval_seconds) or "daily" (at schedule_time in timezone).
    pub schedule_kind: String,
    pub schedule_time: Option<String>,
    pub timezone: Option<String>,
    /// Consecutive failure count (drives retry backoff; resets on success).
    pub attempts: i64,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRoutineRequest {
    pub agent_id: String,
    pub title: String,
    pub schedule_label: String,
    pub interval_seconds: i64,
    pub prompt: String,
    pub schedule_kind: Option<String>,
    pub schedule_time: Option<String>,
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGoalProgressRequest {
    pub progress: i64,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskItem {
    pub id: String,
    pub agent_id: String,
    pub title: String,
    pub subtitle: String,
    pub bucket: String, // "needs_input" | "ready_for_review" | "working" | "resolved"
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalRequest {
    pub id: String,
    pub agent_id: String,
    pub title: String,
    pub description: String,
    pub action_kind: String, // "shell" | "email" | "external_api" | "file_write"
    pub payload: serde_json::Value,
    pub status: String, // "pending" | "approved" | "denied"
    pub created_at: String,
    pub resolved_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connector {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub connected: bool,
    pub scope: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLog {
    pub id: String,
    pub agent_id: Option<String>,
    pub event_type: String,
    pub summary: String,
    pub details: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryFile {
    pub name: String,
    pub content: String,
    pub updated_at: String,
    /// "user" (shared) or "agent" (scoped to one companion).
    pub scope: String,
    pub agent_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatus {
    pub opencode_connected: bool,
    pub opencode_url: String,
    pub opencode_version: Option<String>,
    pub last_error: Option<String>,
    pub kill_switch_paused: bool,
    pub workspace_dir: String,
    pub data_dir: String,
}

/// One durable unit of agent work (a chat turn, a routine execution, or an
/// event-triggered execution). Runs are the source of truth for execution
/// lifecycle; chat messages are their user-visible surface.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub agent_id: String,
    pub kind: String,   // "chat" | "routine" | "trigger"
    pub status: String, // queued|running|waiting_approval|succeeded|failed|interrupted|cancelled
    pub title: String,
    pub routine_id: Option<String>,
    pub opencode_session_id: Option<String>,
    pub prompt_preview: String,
    pub result_preview: String,
    pub error: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

/// One recorded step/event within a run (text delta, reasoning, tool call,
/// permission request, status change), appended in seq order.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunEvent {
    pub id: String,
    pub run_id: String,
    pub seq: i64,
    pub kind: String,
    pub payload: serde_json::Value,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "camelCase")]
pub enum ServerEvent {
    AgentUpdated(Agent),
    MessageCreated(Message),
    TaskUpdated(TaskItem),
    ApprovalUpdated(ApprovalRequest),
    RoutineUpdated(Routine),
    RuntimeStatusChanged(RuntimeStatus),
    AuditLogged(AuditLog),
    RunUpdated(Run),
    RunEventCreated(RunEvent),
}
