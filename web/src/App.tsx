import { useCallback, useEffect, useRef, useState } from "react";
import {
  Brain,
  CheckSquare,
  ClipboardList,
  MessageSquare,
  PauseCircle,
  PlayCircle,
  Plus,
  ScrollText,
  Search,
  Settings,
  X,
} from "lucide-react";
import { api, ensureApiToken, type CreateRoutineData } from "./api";
import { ChatThread } from "./components/ChatThread";
import { InspectorPane } from "./components/InspectorPane";
import { RunsView } from "./components/RunsView";
import { AuditView, MemoryView, SettingsView } from "./components/SecondaryViews";
import { TasksFeedView } from "./components/TasksFeedView";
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

type NavTab = "chat" | "tasks" | "memory" | "runs" | "audit" | "settings";

const ACTIVE_STATUSES = new Set(["queued", "running", "waiting_approval"]);

function errMsg(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

export default function App() {
  const [tab, setTab] = useState<NavTab>("chat");
  const [agents, setAgents] = useState<Agent[]>([]);
  const [selectedAgentId, setSelectedAgentId] = useState<string>("");
  const selectedAgentIdRef = useRef("");
  const [messages, setMessages] = useState<Message[]>([]);
  const [goals, setGoals] = useState<Goal[]>([]);
  const [routines, setRoutines] = useState<Routine[]>([]);
  const [tasks, setTasks] = useState<TaskItem[]>([]);
  const [approvals, setApprovals] = useState<ApprovalRequest[]>([]);
  const [runs, setRuns] = useState<Run[]>([]);
  const [runEvents, setRunEvents] = useState<Record<string, RunEvent[]>>({});
  const [userMemoryFiles, setUserMemoryFiles] = useState<MemoryFile[]>([]);
  const [agentMemoryFiles, setAgentMemoryFiles] = useState<MemoryFile[]>([]);
  const [auditLogs, setAuditLogs] = useState<AuditLog[]>([]);
  const [runtime, setRuntime] = useState<RuntimeStatus | null>(null);

  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const [search, setSearch] = useState("");
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [creatingAgent, setCreatingAgent] = useState(false);
  const [newName, setNewName] = useState("");
  const [newRole, setNewRole] = useState("");
  const [newEmoji, setNewEmoji] = useState("🤖");
  const [newPrompt, setNewPrompt] = useState("");
  const [newWorkspace, setNewWorkspace] = useState("");
  const [newModel, setNewModel] = useState("");

  useEffect(() => {
    selectedAgentIdRef.current = selectedAgentId;
  }, [selectedAgentId]);

  const loadAll = useCallback(async () => {
    try {
      const [a, t, ap, m, l, h, r, g, ro] = await Promise.all([
        api.listAgents(),
        api.listTasks(),
        api.listApprovals(),
        api.listMemory(),
        api.listAudit(),
        api.health(),
        api.listRuns(undefined, 50),
        api.listGoals(),
        api.listRoutines(),
      ]);
      setAgents(a);
      setTasks(t);
      setApprovals(ap);
      setUserMemoryFiles(m);
      setAuditLogs(l);
      setRuntime(h);
      setRuns(r);
      setGoals(g);
      setRoutines(ro);
      setSelectedAgentId(
        (prev) =>
          prev ||
          a.find((x) => x.id === "chief-of-staff")?.id ||
          a[0]?.id ||
          ""
      );
      setLoadError(null);
    } catch (e) {
      setLoadError(errMsg(e));
    } finally {
      setLoading(false);
    }
  }, []);

  const loadAgentDetails = useCallback(async (agentId: string) => {
    if (!agentId) return;
    try {
      const [msgs, mem] = await Promise.all([
        api.listMessages(agentId),
        api.listMemory(agentId),
      ]);
      setMessages(msgs);
      setAgentMemoryFiles(mem);
    } catch (e) {
      setActionError(errMsg(e));
    }
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  useEffect(() => {
    if (selectedAgentId) {
      void loadAgentDetails(selectedAgentId);
      // Read-state is cosmetic; a failure here must not spam the user.
      void api.markAgentRead(selectedAgentId).catch(() => undefined);
    }
  }, [selectedAgentId, loadAgentDetails]);

  // Single live SSE connection for the app's lifetime. Refetches on
  // reconnect so missed events never leave stale views.
  useEffect(() => {
    let es: EventSource | null = null;
    let cancelled = false;
    let openedOnce = false;
    void (async () => {
      let token = "";
      try {
        token = await ensureApiToken();
      } catch {
        // loadAll's error banner covers bootstrap failure.
      }
      if (cancelled) return;
      es = new EventSource(`/api/events?token=${encodeURIComponent(token)}`);
      es.onopen = () => {
        if (openedOnce) {
          void loadAll();
          const id = selectedAgentIdRef.current;
          if (id) void loadAgentDetails(id);
        }
        openedOnce = true;
      };
      es.onmessage = (ev) => {
        try {
          const parsed = JSON.parse(ev.data) as { type: string; data: unknown };
          switch (parsed.type) {
            case "agentUpdated": {
              const updated = parsed.data as Agent;
              setAgents((prev) => {
                const exists = prev.some((a) => a.id === updated.id);
                return exists
                  ? prev.map((a) => (a.id === updated.id ? updated : a))
                  : [...prev, updated];
              });
              break;
            }
            case "messageCreated": {
              const msg = parsed.data as Message;
              if (msg.agentId === selectedAgentIdRef.current) {
                setMessages((prev) =>
                  prev.some((m) => m.id === msg.id) ? prev : [...prev, msg]
                );
              }
              break;
            }
            case "taskUpdated": {
              const task = parsed.data as TaskItem;
              setTasks((prev) => {
                const exists = prev.some((t) => t.id === task.id);
                return exists
                  ? prev.map((t) => (t.id === task.id ? task : t))
                  : [task, ...prev];
              });
              break;
            }
            case "routineUpdated": {
              const routine = parsed.data as Routine;
              setRoutines((prev) => {
                const exists = prev.some((r) => r.id === routine.id);
                return exists
                  ? prev.map((r) => (r.id === routine.id ? routine : r))
                  : [...prev, routine];
              });
              break;
            }
            case "approvalUpdated": {
              const approval = parsed.data as ApprovalRequest;
              setApprovals((prev) => {
                const exists = prev.some((a) => a.id === approval.id);
                return exists
                  ? prev.map((a) => (a.id === approval.id ? approval : a))
                  : [approval, ...prev];
              });
              if (approval.agentId === selectedAgentIdRef.current) {
                void loadAgentDetails(approval.agentId);
              }
              break;
            }
            case "runUpdated": {
              const run = parsed.data as Run;
              setRuns((prev) => {
                const exists = prev.some((r) => r.id === run.id);
                return exists
                  ? prev.map((r) => (r.id === run.id ? run : r))
                  : [run, ...prev];
              });
              break;
            }
            case "runEventCreated": {
              const runEvent = parsed.data as RunEvent;
              setRunEvents((prev) => {
                const cur = prev[runEvent.runId] ?? [];
                if (cur.some((e) => e.id === runEvent.id)) return prev;
                return { ...prev, [runEvent.runId]: [...cur, runEvent].slice(-500) };
              });
              break;
            }
            case "runtimeStatusChanged":
              setRuntime(parsed.data as RuntimeStatus);
              break;
            case "auditLogged": {
              const log = parsed.data as AuditLog;
              setAuditLogs((prev) => [log, ...prev].slice(0, 100));
              break;
            }
          }
        } catch {
          // Ignore malformed keepalive frames
        }
      };
    })();
    return () => {
      cancelled = true;
      es?.close();
    };
  }, [loadAll, loadAgentDetails]);

  const selectedAgent = agents.find((a) => a.id === selectedAgentId) ?? agents[0];
  const selectedGoals = goals.filter((g) => g.agentId === selectedAgent?.id);
  const selectedRoutines = routines.filter((r) => r.agentId === selectedAgent?.id);
  const filteredAgents = agents.filter(
    (a) =>
      a.name.toLowerCase().includes(search.toLowerCase()) ||
      a.role.toLowerCase().includes(search.toLowerCase())
  );

  const activeRun =
    runs.find(
      (r) => r.agentId === selectedAgent?.id && ACTIVE_STATUSES.has(r.status)
    ) ?? null;
  const activeRunEvents = activeRun ? runEvents[activeRun.id] ?? [] : [];
  const streamingText = activeRunEvents
    .filter((e) => e.kind === "text")
    .map((e) => String((e.payload as Record<string, unknown>).delta ?? ""))
    .join("");
  const activityNotes = activeRunEvents
    .filter((e) => e.kind !== "text")
    .slice(-3)
    .map((e) => {
      const phase = String((e.payload as Record<string, unknown>).phase ?? "");
      return `${e.kind}${phase ? ` ${phase}` : ""}`.trim();
    });

  const pendingTaskCount = tasks.filter(
    (t) => t.bucket === "needs_input" || t.bucket === "ready_for_review"
  ).length;
  const activeRunCount = runs.filter((r) => ACTIVE_STATUSES.has(r.status)).length;

  const handleSendMessage = async (content: string) => {
    if (!selectedAgent) throw new Error("No companion selected");
    // Errors propagate to the composer (draft preserved there).
    await api.sendMessage(selectedAgent.id, content);
  };

  const handleResolveApproval = async (approvalId: string, approved: boolean) => {
    try {
      const updated = await api.resolveApproval(approvalId, approved);
      setApprovals((prev) => prev.map((a) => (a.id === updated.id ? updated : a)));
      const id = selectedAgentIdRef.current;
      if (id) await loadAgentDetails(id);
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleTriggerDream = async (agentId: string) => {
    try {
      const file = await api.triggerDream(agentId);
      setAgentMemoryFiles((prev) =>
        prev.map((f) => (f.name === file.name ? file : f))
      );
    } catch (e) {
      setActionError(
        `Dreaming failed: ${errMsg(e)}`
      );
    }
  };

  const handleCancelRun = async (runId: string) => {
    try {
      const updated = await api.cancelRun(runId);
      if (updated) {
        setRuns((prev) => prev.map((r) => (r.id === updated.id ? updated : r)));
      }
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleToggleKillSwitch = async () => {
    try {
      setRuntime(await api.setKillSwitch(!(runtime?.killSwitchPaused ?? false)));
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleRefreshRuntime = async () => {
    try {
      setRuntime(await api.refreshRuntime());
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleToggleRoutine = async (id: string, enabled: boolean) => {
    try {
      const updated = await api.toggleRoutine(id, enabled);
      if (updated) {
        setRoutines((prev) => prev.map((r) => (r.id === updated.id ? updated : r)));
      }
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleRunRoutineNow = async (id: string) => {
    try {
      await api.runRoutineNow(id);
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleFireTrigger = async (id: string) => {
    try {
      await api.fireTrigger(id);
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleCreateRoutine = async (data: CreateRoutineData) => {
    try {
      const created = await api.createRoutine(data);
      setRoutines((prev) => [...prev, created]);
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleCreateGoal = async (data: {
    agentId: string;
    title: string;
    targetMetric: string;
  }) => {
    try {
      const created = await api.createGoal(data);
      setGoals((prev) => [...prev, created]);
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleUpdateGoalProgress = async (goalId: string, progress: number) => {
    try {
      const updated = await api.updateGoalProgress(goalId, progress);
      if (updated) {
        setGoals((prev) => prev.map((g) => (g.id === updated.id ? updated : g)));
      }
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleSaveMemory = async (
    name: string,
    scope: "user" | "agent",
    agentId: string | undefined,
    content: string
  ) => {
    try {
      const updated = await api.writeMemory(name, content, scope, agentId);
      if (updated.scope === "agent") {
        setAgentMemoryFiles((prev) =>
          prev.map((f) => (f.name === updated.name ? updated : f))
        );
      } else {
        setUserMemoryFiles((prev) =>
          prev.map((f) => (f.name === updated.name ? updated : f))
        );
      }
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleResolveTask = async (taskId: string) => {
    try {
      const updated = await api.updateTaskBucket(taskId, "resolved");
      if (updated) {
        setTasks((prev) => prev.map((t) => (t.id === updated.id ? updated : t)));
      }
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleCreateAgent = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newName.trim() || !newRole.trim()) return;
    try {
      const created = await api.createAgent({
        name: newName.trim(),
        role: newRole.trim(),
        avatarEmoji: newEmoji || "🤖",
        systemPrompt: newPrompt.trim() || undefined,
        workspacePath: newWorkspace.trim() || undefined,
        model: newModel.trim() || undefined,
      });
      setAgents((prev) => [...prev, created]);
      setNewName("");
      setNewRole("");
      setNewPrompt("");
      setNewWorkspace("");
      setNewModel("");
      setCreatingAgent(false);
      setSelectedAgentId(created.id);
      setTab("chat");
    } catch (err) {
      setActionError(errMsg(err));
    }
  };

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#FAF9F7] text-[#171717]">
      {/* Left Sidebar */}
      <aside className="flex w-72 shrink-0 flex-col border-r border-black/[0.06] bg-[#FAF9F7]">
        <div className="flex items-center justify-between px-4 pt-4 pb-2">
          <div className="flex items-center gap-2">
            <div className="flex h-7 w-7 items-center justify-center rounded-xl bg-[#171717] text-xs font-bold text-white">
              OB
            </div>
            <span className="text-[15px] font-semibold tracking-tight">OpenBud</span>
          </div>

          <button
            onClick={() => void handleToggleKillSwitch()}
            className={`inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium transition ${
              runtime?.killSwitchPaused
                ? "bg-rose-100 text-rose-700 hover:bg-rose-200"
                : "bg-emerald-50 text-emerald-700 hover:bg-emerald-100"
            }`}
            title="Global kill switch for background routines"
            aria-label={
              runtime?.killSwitchPaused
                ? "Kill switch active — resume routines"
                : "Pause all background routines (kill switch)"
            }
            aria-pressed={!!runtime?.killSwitchPaused}
          >
            {runtime?.killSwitchPaused ? (
              <>
                <PlayCircle className="h-3.5 w-3.5" /> Paused
              </>
            ) : (
              <>
                <PauseCircle className="h-3.5 w-3.5" /> Active
              </>
            )}
          </button>
        </div>

        <div className="px-3 py-2">
          <div className="flex items-center gap-2 rounded-xl border border-black/[0.07] bg-white px-2.5 py-1.5">
            <Search className="h-3.5 w-3.5 text-neutral-400" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search companions..."
              aria-label="Search companions"
              className="w-full bg-transparent text-xs text-neutral-800 placeholder:text-neutral-400 focus:outline-none"
            />
          </div>
        </div>

        <nav className="grid grid-cols-6 gap-1 px-3 pb-2" aria-label="Primary">
          <NavButton
            active={tab === "chat"}
            onClick={() => setTab("chat")}
            icon={<MessageSquare className="h-3.5 w-3.5" />}
            label="Chat"
          />
          <NavButton
            active={tab === "tasks"}
            onClick={() => setTab("tasks")}
            icon={<CheckSquare className="h-3.5 w-3.5" />}
            label="Tasks"
            badge={pendingTaskCount}
          />
          <NavButton
            active={tab === "memory"}
            onClick={() => setTab("memory")}
            icon={<Brain className="h-3.5 w-3.5" />}
            label="Memory"
          />
          <NavButton
            active={tab === "runs"}
            onClick={() => setTab("runs")}
            icon={<ClipboardList className="h-3.5 w-3.5" />}
            label="Runs"
            badge={activeRunCount}
          />
          <NavButton
            active={tab === "audit"}
            onClick={() => setTab("audit")}
            icon={<ScrollText className="h-3.5 w-3.5" />}
            label="Audit"
          />
          <NavButton
            active={tab === "settings"}
            onClick={() => setTab("settings")}
            icon={<Settings className="h-3.5 w-3.5" />}
            label="Settings"
          />
        </nav>

        <div className="flex items-center justify-between px-4 pt-2 pb-1">
          <span className="text-[11px] font-semibold uppercase tracking-wider text-neutral-400">
            Companions
          </span>
          <button
            onClick={() => setCreatingAgent(!creatingAgent)}
            className="rounded-md p-1 text-neutral-500 hover:bg-black/5 hover:text-neutral-900"
            title="New companion"
            aria-label="Create a new companion"
            aria-expanded={creatingAgent}
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
        </div>

        {creatingAgent && (
          <form
            onSubmit={(e) => void handleCreateAgent(e)}
            className="mx-3 mb-2 space-y-2 rounded-xl border border-black/[0.08] bg-white p-3 shadow-xs"
          >
            <div className="flex gap-1.5">
              <input
                value={newEmoji}
                onChange={(e) => setNewEmoji(e.target.value)}
                className="w-10 rounded-lg border border-black/10 text-center text-sm"
                maxLength={2}
                aria-label="Avatar emoji"
              />
              <input
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                placeholder="Companion name"
                aria-label="Companion name"
                className="flex-1 rounded-lg border border-black/10 px-2.5 py-1 text-xs focus:border-black/25 focus:outline-none"
              />
            </div>
            <input
              value={newRole}
              onChange={(e) => setNewRole(e.target.value)}
              placeholder="Role / goal..."
              aria-label="Role or goal"
              className="w-full rounded-lg border border-black/10 px-2.5 py-1 text-xs focus:border-black/25 focus:outline-none"
            />
            <textarea
              value={newPrompt}
              onChange={(e) => setNewPrompt(e.target.value)}
              placeholder="System prompt (optional — personality & instructions)"
              aria-label="System prompt (optional)"
              rows={2}
              className="w-full resize-none rounded-lg border border-black/10 px-2.5 py-1 text-xs focus:border-black/25 focus:outline-none"
            />
            <input
              value={newWorkspace}
              onChange={(e) => setNewWorkspace(e.target.value)}
              placeholder="Workspace folder (optional, default: app workspace)"
              aria-label="Workspace folder (optional)"
              className="w-full rounded-lg border border-black/10 px-2.5 py-1 text-xs focus:border-black/25 focus:outline-none"
            />
            <input
              value={newModel}
              onChange={(e) => setNewModel(e.target.value)}
              placeholder="Model (optional, e.g. opencode/muse-ember-1.1-free)"
              aria-label="Model (optional, format provider/model)"
              title="Format: providerID/model-id, e.g. opencode/muse-ember-1.1-free. Leave empty for the server default."
              className="w-full rounded-lg border border-black/10 px-2.5 py-1 text-xs focus:border-black/25 focus:outline-none"
            />
            <div className="flex justify-end gap-1.5">
              <button
                type="button"
                onClick={() => setCreatingAgent(false)}
                className="rounded-lg px-2 py-1 text-xs text-neutral-500"
              >
                Cancel
              </button>
              <button
                type="submit"
                className="rounded-lg bg-[#171717] px-2.5 py-1 text-xs font-medium text-white"
              >
                Create
              </button>
            </div>
          </form>
        )}

        <div className="flex-1 space-y-1 overflow-y-auto px-2.5 py-1">
          {filteredAgents.map((agent) => {
            const active = tab === "chat" && agent.id === selectedAgent?.id;
            const isWorking = runs.some(
              (r) => r.agentId === agent.id && ACTIVE_STATUSES.has(r.status)
            );
            const pendingApprovals = approvals.filter(
              (a) => a.agentId === agent.id && a.status === "pending"
            ).length;
            return (
              <button
                key={agent.id}
                onClick={() => {
                  setSelectedAgentId(agent.id);
                  setTab("chat");
                }}
                className={`flex w-full items-center gap-3 rounded-2xl px-3 py-2.5 text-left transition ${
                  active
                    ? "border border-black/[0.06] bg-white shadow-xs"
                    : "hover:bg-black/[0.035]"
                }`}
                aria-label={`Open ${agent.name}${isWorking ? " (working)" : ""}`}
              >
                <div
                  className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full text-lg"
                  style={{ backgroundColor: `${agent.avatarColor}22`, color: agent.avatarColor }}
                  aria-hidden="true"
                >
                  {agent.avatarEmoji}
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between gap-1">
                    <span className="truncate text-[13px] font-semibold text-[#171717]">
                      {agent.name}
                    </span>
                    <span className="flex shrink-0 items-center gap-1">
                      {isWorking && (
                        <span
                          className="h-2 w-2 animate-pulse rounded-full bg-blue-500"
                          title="Working"
                        />
                      )}
                      {pendingApprovals > 0 && (
                        <span
                          className="h-2 w-2 rounded-full bg-amber-500"
                          title={`${pendingApprovals} approval(s) needed`}
                        />
                      )}
                      {agent.unreadCount > 0 && (
                        <span
                          className="h-2 w-2 rounded-full bg-[#3B82F6]"
                          title={`${agent.unreadCount} unread`}
                        />
                      )}
                    </span>
                  </div>
                  <p className="truncate text-[11px] text-neutral-500">
                    {agent.lastMessagePreview || agent.role}
                  </p>
                </div>
              </button>
            );
          })}
          {!loading && agents.length === 0 && (
            <p className="px-3 py-4 text-xs text-neutral-400">
              No companions yet — create your first one with + above.
            </p>
          )}
        </div>
      </aside>

      {/* Main column */}
      <div className="flex min-w-0 flex-1 flex-col">
        {loadError && (
          <div
            role="alert"
            className="flex items-center gap-3 border-b border-rose-200 bg-rose-50 px-5 py-2.5 text-xs text-rose-800"
          >
            <span className="flex-1">
              Couldn’t load OpenBud data: {loadError}
            </span>
            <button
              onClick={() => void loadAll()}
              className="rounded-lg bg-rose-100 px-2.5 py-1 font-medium hover:bg-rose-200"
            >
              Retry
            </button>
            <button
              onClick={() => setLoadError(null)}
              aria-label="Dismiss load error"
              className="rounded-md p-1 hover:bg-rose-100"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}
        {actionError && (
          <div
            role="alert"
            className="flex items-center gap-3 border-b border-amber-200 bg-amber-50 px-5 py-2.5 text-xs text-amber-900"
          >
            <span className="flex-1">{actionError}</span>
            <button
              onClick={() => setActionError(null)}
              aria-label="Dismiss error"
              className="rounded-md p-1 hover:bg-amber-100"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        {loading && agents.length === 0 ? (
          <div role="status" className="flex flex-1 items-center justify-center">
            <p className="text-sm text-neutral-400">Loading OpenBud…</p>
          </div>
        ) : (
          <>
            {tab === "chat" && selectedAgent && (
              <div className="flex min-h-0 flex-1">
                <ChatThread
                  agent={selectedAgent}
                  messages={messages}
                  runtime={runtime}
                  inspectorOpen={inspectorOpen}
                  onToggleInspector={() => setInspectorOpen((v) => !v)}
                  onSendMessage={handleSendMessage}
                  onResolveApproval={handleResolveApproval}
                  onTriggerDream={() => handleTriggerDream(selectedAgent.id)}
                  activeRun={activeRun}
                  streamingText={streamingText}
                  activityNotes={activityNotes}
                  onCancelRun={handleCancelRun}
                />
                {inspectorOpen && (
                  <>
                    <button
                      aria-label="Close inspector"
                      onClick={() => setInspectorOpen(false)}
                      className="fixed inset-0 z-30 bg-black/20 lg:hidden"
                    />
                    <InspectorPane
                      agent={selectedAgent}
                      goals={selectedGoals}
                      routines={selectedRoutines}
                      runtime={runtime}
                      onToggleRoutine={handleToggleRoutine}
                      onRunRoutineNow={handleRunRoutineNow}
                      onFireTrigger={handleFireTrigger}
                      onCreateRoutine={handleCreateRoutine}
                      onCreateGoal={handleCreateGoal}
                      onUpdateGoalProgress={handleUpdateGoalProgress}
                      onClose={() => setInspectorOpen(false)}
                    />
                  </>
                )}
              </div>
            )}

            {tab === "chat" && !selectedAgent && (
              <div className="flex flex-1 items-center justify-center p-8 text-center text-sm text-neutral-400">
                Create a companion to get started.
              </div>
            )}

            {tab === "tasks" && (
              <TasksFeedView
                tasks={tasks}
                agents={agents}
                onOpenAgent={(agentId) => {
                  setSelectedAgentId(agentId);
                  setTab("chat");
                }}
                onResolveTask={handleResolveTask}
              />
            )}

            {tab === "memory" && selectedAgent && (
              <MemoryView
                userFiles={userMemoryFiles}
                agentFiles={agentMemoryFiles}
                agentName={selectedAgent.name}
                agentId={selectedAgent.id}
                onSaveFile={handleSaveMemory}
                onTriggerDream={handleTriggerDream}
              />
            )}

            {tab === "runs" && (
              <RunsView
                runs={runs}
                agents={agents}
                onCancelRun={handleCancelRun}
                onOpenAgent={(agentId) => {
                  setSelectedAgentId(agentId);
                  setTab("chat");
                }}
              />
            )}

            {tab === "audit" && <AuditView logs={auditLogs} />}

            {tab === "settings" && (
              <SettingsView
                runtime={runtime}
                onToggleKillSwitch={handleToggleKillSwitch}
                onRefreshRuntime={handleRefreshRuntime}
              />
            )}
          </>
        )}
      </div>
    </div>
  );
}

function NavButton({
  active,
  onClick,
  icon,
  label,
  badge,
}: {
  active: boolean;
  onClick: () => void;
  icon: React.ReactNode;
  label: string;
  badge?: number;
}) {
  return (
    <button
      onClick={onClick}
      className={`relative flex flex-col items-center justify-center gap-0.5 rounded-xl py-1.5 text-[10px] font-medium transition ${
        active
          ? "border border-black/[0.06] bg-white text-[#171717] shadow-2xs"
          : "text-neutral-500 hover:bg-black/[0.04]"
      }`}
      aria-pressed={active}
      aria-label={badge ? `${label}, ${badge} active` : label}
    >
      {icon}
      <span>{label}</span>
      {badge !== undefined && badge > 0 && (
        <span className="absolute top-0.5 right-1.5 flex h-3.5 min-w-3.5 items-center justify-center rounded-full bg-[#3B82F6] px-1 text-[9px] font-bold text-white">
          {badge}
        </span>
      )}
    </button>
  );
}
