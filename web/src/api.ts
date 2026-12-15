import type {
  Agent,
  ApprovalRequest,
  AuditLog,
  Connector,
  Goal,
  MemoryFile,
  Message,
  Routine,
  RuntimeStatus,
  TaskItem,
} from "./types";

let cachedToken: string | null = null;
let tokenPromise: Promise<string> | null = null;

/** Fetch (once) and cache the per-launch API token from same-origin bootstrap. */
export function ensureApiToken(): Promise<string> {
  if (cachedToken) return Promise.resolve(cachedToken);
  tokenPromise ??= fetch("/api/bootstrap")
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

async function req<T>(path: string, init?: RequestInit): Promise<T> {
  const token = await ensureApiToken();
  const res = await fetch(`/api${path}`, {
    headers: { "Content-Type": "application/json", "x-openbud-token": token },
    ...init,
  });
  if (!res.ok) {
    const text = await res.text();
    throw new Error(text || `HTTP ${res.status}`);
  }
  return res.json();
}

export const api = {
  health: () => req<RuntimeStatus>("/health"),
  refreshRuntime: () => req<RuntimeStatus>("/runtime/refresh", { method: "POST" }),
  setKillSwitch: (paused: boolean) =>
    req<RuntimeStatus>("/kill-switch", {
      method: "POST",
      body: JSON.stringify({ paused }),
    }),
  triggerDream: () => req<MemoryFile>("/dream", { method: "POST" }),

  listAgents: () => req<Agent[]>("/agents"),
  createAgent: (data: { name: string; role: string; avatarEmoji?: string; avatarColor?: string }) =>
    req<Agent>("/agents", { method: "POST", body: JSON.stringify(data) }),
  markAgentRead: (id: string) => req<Agent | null>(`/agents/${id}/read`, { method: "POST" }),

  listMessages: (agentId: string) => req<Message[]>(`/agents/${agentId}/messages`),
  sendMessage: (agentId: string, content: string) =>
    req<Message>(`/agents/${agentId}/messages`, {
      method: "POST",
      body: JSON.stringify({ content }),
    }),

  listGoals: (agentId?: string) =>
    req<Goal[]>(agentId ? `/goals?agent_id=${encodeURIComponent(agentId)}` : "/goals"),
  createGoal: (data: { agentId: string; title: string; targetMetric: string }) =>
    req<Goal>("/goals", { method: "POST", body: JSON.stringify(data) }),

  listRoutines: (agentId?: string) =>
    req<Routine[]>(agentId ? `/routines?agent_id=${encodeURIComponent(agentId)}` : "/routines"),
  createRoutine: (data: {
    agentId: string;
    title: string;
    scheduleLabel: string;
    intervalSeconds: number;
    prompt: string;
  }) => req<Routine>("/routines", { method: "POST", body: JSON.stringify(data) }),
  toggleRoutine: (id: string, enabled: boolean) =>
    req<Routine | null>(`/routines/${id}/toggle`, {
      method: "POST",
      body: JSON.stringify({ enabled }),
    }),
  runRoutineNow: (id: string) => req<Routine>(`/routines/${id}/run`, { method: "POST" }),

  listTasks: () => req<TaskItem[]>("/tasks"),
  updateTaskBucket: (id: string, bucket: string) =>
    req<TaskItem | null>(`/tasks/${id}/bucket`, {
      method: "POST",
      body: JSON.stringify({ bucket }),
    }),

  listApprovals: () => req<ApprovalRequest[]>("/approvals"),
  resolveApproval: (id: string, approved: boolean) =>
    req<ApprovalRequest>(`/approvals/${id}/resolve`, {
      method: "POST",
      body: JSON.stringify({ approved }),
    }),

  listConnectors: () => req<Connector[]>("/connectors"),
  toggleConnector: (id: string, enabled: boolean) =>
    req<Connector | null>(`/connectors/${id}/toggle`, {
      method: "POST",
      body: JSON.stringify({ enabled }),
    }),

  listMemory: () => req<MemoryFile[]>("/memory"),
  writeMemory: (name: string, content: string) =>
    req<MemoryFile>(`/memory/${encodeURIComponent(name)}`, {
      method: "PUT",
      body: JSON.stringify({ content }),
    }),

  listAudit: () => req<AuditLog[]>("/audit"),
};
