export interface Agent {
  id: string;
  name: string;
  role: string;
  avatarEmoji: string;
  avatarColor: string;
  systemPrompt: string;
  workspacePath: string;
  opencodeSessionId: string | null;
  status: "idle" | "working" | "needs_input" | "paused" | string;
  unreadCount: number;
  lastMessagePreview: string;
  lastActiveAt: string;
  createdAt: string;
}

export interface Message {
  id: string;
  agentId: string;
  role: "user" | "assistant" | "system" | string;
  content: string;
  cardType?: "approval" | "digest" | "artifact" | "routine" | string | null;
  cardPayload?: Record<string, unknown> | null;
  createdAt: string;
}

export interface Goal {
  id: string;
  agentId: string;
  title: string;
  targetMetric: string;
  status: string;
  progress: number;
  createdAt: string;
}

export interface Routine {
  id: string;
  agentId: string;
  title: string;
  scheduleLabel: string;
  intervalSeconds: number;
  prompt: string;
  enabled: boolean;
  lastRunAt: string | null;
  nextRunAt: string;
  createdAt: string;
}

export interface TaskItem {
  id: string;
  agentId: string;
  title: string;
  subtitle: string;
  bucket: "needs_input" | "ready_for_review" | "working" | "resolved" | string;
  createdAt: string;
  updatedAt: string;
}

export interface ApprovalRequest {
  id: string;
  agentId: string;
  title: string;
  description: string;
  actionKind: string;
  payload: Record<string, unknown>;
  status: "pending" | "approved" | "denied" | string;
  createdAt: string;
  resolvedAt: string | null;
}

export interface Connector {
  id: string;
  name: string;
  category: string;
  description: string;
  connected: boolean;
  scope: string;
}

export interface AuditLog {
  id: string;
  agentId: string | null;
  eventType: string;
  summary: string;
  details: string | null;
  createdAt: string;
}

export interface MemoryFile {
  name: string;
  content: string;
  updatedAt: string;
}

export interface RuntimeStatus {
  opencodeConnected: boolean;
  opencodeUrl: string;
  opencodeVersion: string | null;
  lastError: string | null;
  killSwitchPaused: boolean;
  workspaceDir: string;
}
