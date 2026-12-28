import type {
  Agent,
  ApprovalRequest,
  AuditLog,
  Goal,
  MemoryFile,
  Message,
  Routine,
  Run,
  RunEvent,
  RuntimeStatus,
  TaskItem,
} from "./types";

let cachedToken: string | null = null;
let tokenPromise: Promise<string> | null = null;

/** Fetch (once) and cache the per-launch API token from same-origin bootstrap. */
export function ensureApiToken(refresh = false): Promise<string> {
  if (refresh) {
    cachedToken = null;
    tokenPromise = null;
  }
  if (cachedToken) return Promise.resolve(cachedToken);
  tokenPromise ??= fetch("/api/bootstrap", { cache: "no-store" })
    .then(async (r) => {
      if (!r.ok) throw new Error(`bootstrap failed: HTTP ${r.status}`);
      const data = (await r.json()) as { token: string };
      cachedToken = data.token;
      return data.token;
    })
    .catch((e) => {
      tokenPromise = null;
      throw e;
    });
  return tokenPromise;
}

export async function req<T>(
  path: string,
  init?: RequestInit,
  retry = true,
): Promise<T> {
  const token = await ensureApiToken();
  const res = await fetch(`/api${path}`, {
    headers: { "Content-Type": "application/json", "x-openbud-token": token },
    ...init,
  });
  if (res.status === 401 && retry) {
    if (cachedToken === token) await ensureApiToken(true);
    return req<T>(path, init, false);
  }
  if (!res.ok) {
    const text = await res.text();
    throw new Error(text || `HTTP ${res.status}`);
  }
  return res.json();
}

export interface CreateAgentData {
  name: string;
  role: string;
  avatarEmoji?: string;
  avatarColor?: string;
  systemPrompt?: string;
  workspacePath?: string;
  model?: string;
}

export interface CreateRoutineData {
  agentId: string;
  title: string;
  scheduleLabel: string;
  intervalSeconds: number;
  prompt: string;
  scheduleKind?: string;
  scheduleTime?: string;
  timezone?: string;
}

export const api = {
  mcp: (name?: string, enabled?: boolean, workspace = "") =>
    name
      ? req<Record<string, string>>(
          `/mcp/${encodeURIComponent(name)}${workspace}`,
          {
            method: "PUT",
            body: JSON.stringify({ enabled }),
          },
        )
      : req<Record<string, string>>("/mcp" + workspace),
  models: () => req<string[]>("/models"),
  health: () => req<RuntimeStatus>("/health"),
  refreshRuntime: () =>
    req<RuntimeStatus>("/runtime/refresh", { method: "POST" }),
  setKillSwitch: (paused: boolean) =>
    req<RuntimeStatus>("/kill-switch", {
      method: "POST",
      body: JSON.stringify({ paused }),
    }),
  triggerDream: (agentId?: string) =>
    req<MemoryFile>("/dream", {
      method: "POST",
      body: JSON.stringify(agentId ? { agentId } : {}),
    }),

  listAgents: () => req<Agent[]>("/agents"),
  editAgent: (id: string, data: CreateAgentData) =>
    req<Agent>(`/agents/${id}`, { method: "PUT", body: JSON.stringify(data) }),
  createAgent: (data: CreateAgentData) =>
    req<Agent>("/agents", { method: "POST", body: JSON.stringify(data) }),
  markAgentRead: (id: string) =>
    req<Agent | null>(`/agents/${id}/read`, { method: "POST" }),

  listMessages: (agentId: string) =>
    req<Message[]>(`/agents/${agentId}/messages`),
  sendMessage: (agentId: string, content: string) =>
    req<Message>(`/agents/${agentId}/messages`, {
      method: "POST",
      body: JSON.stringify({ content }),
    }),

  listGoals: (agentId?: string) =>
    req<Goal[]>(
      agentId ? `/goals?agent_id=${encodeURIComponent(agentId)}` : "/goals",
    ),
  createGoal: (data: {
    agentId: string;
    title: string;
    target_metric?: string;
    targetMetric: string;
  }) => req<Goal>("/goals", { method: "POST", body: JSON.stringify(data) }),
  updateGoalProgress: (id: string, progress: number, status?: string) =>
    req<Goal | null>(`/goals/${id}/progress`, {
      method: "POST",
      body: JSON.stringify({ progress, status }),
    }),

  listRoutines: (agentId?: string) =>
    req<Routine[]>(
      agentId
        ? `/routines?agent_id=${encodeURIComponent(agentId)}`
        : "/routines",
    ),
  createRoutine: (data: CreateRoutineData) =>
    req<Routine>("/routines", { method: "POST", body: JSON.stringify(data) }),
  toggleRoutine: (id: string, enabled: boolean) =>
    req<Routine | null>(`/routines/${id}/toggle`, {
      method: "POST",
      body: JSON.stringify({ enabled }),
    }),
  runRoutineNow: (id: string) =>
    req<Routine>(`/routines/${id}/run`, { method: "POST" }),
  fireTrigger: (id: string) =>
    req<Routine>(`/triggers/${id}/fire`, { method: "POST" }),

  listTasks: () => req<TaskItem[]>("/tasks"),
  updateTaskBucket: (id: string, bucket: string) =>
    req<TaskItem | null>(`/tasks/${id}/bucket`, {
      method: "POST",
      body: JSON.stringify({ bucket }),
    }),

  listApprovals: () => req<ApprovalRequest[]>("/approvals"),
  answerQuestion: (id:string, answers:string[][]|null) =>
    req<ApprovalRequest>(`/questions/${id}`, {
      method:"POST", body: JSON.stringify(answers === null ? {reject:true} : {answers}),
    }),

  resolveApproval: (id: string, approved: boolean) =>
    req<ApprovalRequest>(`/approvals/${id}/resolve`, {
      method: "POST",
      body: JSON.stringify({ approved }),
    }),

  listRuns: (agentId?: string, limit = 50) =>
    req<Run[]>(
      `/runs?limit=${limit}${agentId ? `&agent_id=${encodeURIComponent(agentId)}` : ""}`,
    ),
  listRunEvents: (runId: string) => req<RunEvent[]>(`/runs/${runId}/events`),
  cancelRun: (runId: string) =>
    req<Run | null>(`/runs/${runId}/cancel`, { method: "POST" }),

  listMemory: (agentId?: string) =>
    req<MemoryFile[]>(
      agentId ? `/memory?agent_id=${encodeURIComponent(agentId)}` : "/memory",
    ),
  writeMemory: (
    name: string,
    content: string,
    scope: "user" | "agent" = "user",
    agentId?: string,
  ) =>
    req<MemoryFile>(`/memory/${encodeURIComponent(name)}`, {
      method: "PUT",
      body: JSON.stringify({ content, scope, agentId }),
    }),

  listAudit: () => req<AuditLog[]>("/audit"),
};
