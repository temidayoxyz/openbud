import { BudAvatar } from "./components/BudAvatar";
import { Setup } from "./components/Setup";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  Menu,
  Moon,
  Sun,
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
import {
  AuditView,
  MemoryView,
  SettingsView,
} from "./components/SecondaryViews";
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
  useEffect(() => {
    const attend = () => {
      const pending = approvals.find((a) => a.status === "pending");
      if (pending) {
        setSelectedAgentId(pending.agentId);
        setTab("chat");
      } else setTab("tasks");
    };
    const showTasks = () => setTab("tasks");
    const showRuns = () => setTab("runs");
    window.addEventListener("openbud-attention", attend);
    window.addEventListener("openbud-tasks", showTasks);
    window.addEventListener("openbud-runs", showRuns);
    return () => {
      window.removeEventListener("openbud-attention", attend);
      window.removeEventListener("openbud-tasks", showTasks);
      window.removeEventListener("openbud-runs", showRuns);
    };
  }, [approvals]);
  const [runs, setRuns] = useState<Run[]>([]);
  const [runEvents, setRunEvents] = useState<Record<string, RunEvent[]>>({});
  const [userMemoryFiles, setUserMemoryFiles] = useState<MemoryFile[]>([]);
  const [agentMemoryFiles, setAgentMemoryFiles] = useState<MemoryFile[]>([]);
  const [auditLogs, setAuditLogs] = useState<AuditLog[]>([]);
  const [runtime, setRuntime] = useState<RuntimeStatus | null>(null);

  const loadSequence = useRef(0);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const [search, setSearch] = useState("");
  const [inspectorOpen, setInspectorOpen] = useState(false);
  const [historyOpen, showHistory] = useState(false);
  const [menu, setMenu] = useState(false);
  const [connected, setConnected] = useState(false);
  const [dark, setDark] = useState(() => {
    const theme = localStorage.getItem("openbud.theme");
    return theme ? theme === "dark" : true;
  });
  useEffect(() => {
    document.documentElement.dataset.theme = dark ? "dark" : "light";
  }, [dark]);
  useEffect(() => {
    function close(e: KeyboardEvent) {
      if (document.querySelector("dialog[open]")) return;
      if (
        (e.metaKey || e.ctrlKey) &&
        e.key.toLowerCase() === "k" &&
        document.querySelector(".conversation")
      ) {
        e.preventDefault();
        setMenu(false);
        setInspectorOpen(true);
        showHistory(true);
        requestAnimationFrame(() =>
          document
            .querySelector<HTMLInputElement>(".past-search input")
            ?.focus(),
        );
      }
      if (e.key === "Escape") {
        setMenu(false);
        setInspectorOpen(false);
      }
    }
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, []);
  const detailsRequest = useRef(0);
  const [pendingDraft, setPendingDraft] = useState<{
    id: string;
    task: string;
  }>();
  const [editing, setEditing] = useState<Agent>();
  const [creatingAgent, setCreatingAgent] = useState(false);
  useEffect(() => {
    selectedAgentIdRef.current = selectedAgentId;
  }, [selectedAgentId]);

  const loadAll = useCallback(async () => {
    const sequence = ++loadSequence.current;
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
      if (sequence !== loadSequence.current) return;
      setAgents(a);
      setTasks(t);
      setApprovals(ap);
      setUserMemoryFiles(m);
      setAuditLogs(l);
      setRuntime(h);
      setRuns(r);
      for (const run of r.filter((item) => ACTIVE_STATUSES.has(item.status))) {
        void api
          .listRunEvents(run.id)
          .then((history) => {
            setRunEvents((prev) => {
              const merged = new Map(
                [...history, ...(prev[run.id] ?? [])].map((e) => [e.seq, e]),
              );
              return {
                ...prev,
                [run.id]: [...merged.values()]
                  .sort((a, b) => a.seq - b.seq)
                  .slice(-8192),
              };
            });
          })
          .catch((e) => setActionError(errMsg(e)));
      }
      setGoals(g);
      setRoutines(ro);
      setSelectedAgentId((prev) => prev || a[0]?.id || "");
      setLoadError(null);
    } catch (e) {
      if (sequence === loadSequence.current) setLoadError(errMsg(e));
    } finally {
      if (sequence === loadSequence.current) setLoading(false);
    }
  }, []);

  const loadAgentDetails = useCallback(async (agentId: string) => {
    if (!agentId) return;
    const request = ++detailsRequest.current;
    try {
      const [msgs, mem] = await Promise.all([
        api.listMessages(agentId),
        api.listMemory(agentId),
      ]);
      if (
        request !== detailsRequest.current ||
        agentId !== selectedAgentIdRef.current
      )
        return;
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
      setMessages([]);
      setAgentMemoryFiles([]);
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
    let timer: number;
    let delay = 1000;
    function reconnect() {
      es?.close();
      if (cancelled) return;
      setConnected(false);
      timer = window.setTimeout(connect, delay);
      delay = Math.min(delay * 2, 15000);
    }
    function sync() {
      void loadAll();
      const id = selectedAgentIdRef.current;
      if (id) void loadAgentDetails(id);
    }
    async function connect() {
      let token: string;
      try {
        token = await ensureApiToken(true);
      } catch {
        reconnect();
        return;
      }
      if (cancelled) return;
      es = new EventSource(`/api/events?token=${encodeURIComponent(token)}`);
      es.onerror = reconnect;
      es.addEventListener("resync", sync);
      es.onopen = () => {
        setConnected(true);
        delay = 1000;
        sync();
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
                  prev.some((m) => m.id === msg.id) ? prev : [...prev, msg],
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
              if (!ACTIVE_STATUSES.has(run.status)) {
                setRunEvents((prev) => {
                  const next = { ...prev };
                  delete next[run.id];
                  return next;
                });
              }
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
                // Bound active stream state. The persisted timeline remains available via Runs.
                return {
                  ...prev,
                  [runEvent.runId]: [...cur, runEvent].slice(-8192),
                };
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
    }
    void connect();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
      es?.close();
    };
  }, [loadAll, loadAgentDetails]);

  const selectedAgent =
    agents.find((a) => a.id === selectedAgentId) ?? agents[0];
  const selectedGoals = goals.filter((g) => g.agentId === selectedAgent?.id);
  const selectedRoutines = routines.filter(
    (r) => r.agentId === selectedAgent?.id,
  );
  const filteredAgents = agents.filter(
    (a) =>
      a.name.toLowerCase().includes(search.toLowerCase()) ||
      a.role.toLowerCase().includes(search.toLowerCase()),
  );

  const activeRun =
    runs.find(
      (r) =>
        r.kind === "chat" &&
        r.agentId === selectedAgent?.id &&
        ["running", "waiting_approval"].includes(r.status),
    ) ??
    runs.find(
      (r) =>
        r.kind === "chat" &&
        r.agentId === selectedAgent?.id &&
        r.status === "queued",
    ) ??
    null;
  const activeRunEvents = activeRun ? (runEvents[activeRun.id] ?? []) : [];
  const streamingText = activeRunEvents
    .filter((e) => e.kind === "text")
    .map((e) => String((e.payload as Record<string, unknown>).delta ?? ""))
    .join("");
  const tools = new Map<string, string>();
  for (const { kind, payload } of activeRunEvents) {
    if (!kind.startsWith("session.tool.") || !payload.tool) continue;
    const phase = kind.endsWith(".success")
      ? "Complete"
      : kind.endsWith(".failed")
        ? "Failed"
        : "Running";
    tools.set(String(payload.callID), String(payload.tool) + " · " + phase);
  }
  const activityNotes = Array.from(tools.values()).slice(-3);

  const pendingTaskCount = tasks.filter(
    (t) => t.bucket === "needs_input" || t.bucket === "ready_for_review",
  ).length;
  const activeRunCount = runs.filter((r) =>
    ACTIVE_STATUSES.has(r.status),
  ).length;

  const handleSendMessage = async (content: string) => {
    if (!selectedAgent) throw new Error("No Bud selected");
    // Errors propagate to the composer (draft preserved there).
    await api.sendMessage(selectedAgent.id, content);
  };

  const handleResolveApproval = async (
    approvalId: string,
    approved: boolean,
  ) => {
    try {
      const updated = await api.resolveApproval(approvalId, approved);
      setApprovals((prev) =>
        prev.map((a) => (a.id === updated.id ? updated : a)),
      );
      const id = selectedAgentIdRef.current;
      if (id) await loadAgentDetails(id);
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleTriggerDream = async (agentId: string) => {
    try {
      const file = await api.triggerDream(agentId);
      if (agentId !== selectedAgentIdRef.current) return;
      setAgentMemoryFiles((prev) =>
        prev.map((f) => (f.name === file.name ? file : f)),
      );
    } catch (e) {
      setActionError(`Dreaming failed: ${errMsg(e)}`);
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
      setRuntime(
        await api.setKillSwitch(!(runtime?.killSwitchPaused ?? false)),
      );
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
        setRoutines((prev) =>
          prev.map((r) => (r.id === updated.id ? updated : r)),
        );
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
      setRoutines((prev) =>
        prev.some((r) => r.id === created.id) ? prev : [...prev, created],
      );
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
        setGoals((prev) =>
          prev.map((g) => (g.id === updated.id ? updated : g)),
        );
      }
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  const handleSaveMemory = async (
    name: string,
    scope: "user" | "agent",
    agentId: string | undefined,
    content: string,
  ) => {
    try {
      const updated = await api.writeMemory(name, content, scope, agentId);
      if (updated.scope === "agent") {
        if (agentId !== selectedAgentIdRef.current) return;
        setAgentMemoryFiles((prev) =>
          prev.map((f) => (f.name === updated.name ? updated : f)),
        );
      } else {
        setUserMemoryFiles((prev) =>
          prev.map((f) => (f.name === updated.name ? updated : f)),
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
        setTasks((prev) =>
          prev.map((t) => (t.id === updated.id ? updated : t)),
        );
      }
    } catch (e) {
      setActionError(errMsg(e));
    }
  };

  if (!agents.length && (loading || loadError)) {
    return (
      <main className="grid min-h-dvh place-content-center gap-4 bg-surface p-8 text-sm text-ink">
        {loadError ? (
          <>
            <p role="alert">Couldn’t open your workspace. {loadError}</p>
            <button className="primary" onClick={() => void loadAll()}>
              Retry
            </button>
          </>
        ) : (
          <p role="status">Opening OpenBud…</p>
        )}
      </main>
    );
  }
  if (!agents.length || creatingAgent || editing) {
    return (
      <Setup
        dark={dark}
        toggleTheme={() => {
          localStorage.setItem("openbud.theme", dark ? "light" : "dark");
          setDark(!dark);
        }}
        first={!agents.length}
        runtime={runtime}
        existing={editing}
        onRefresh={handleRefreshRuntime}
        onCancel={() => {
          setCreatingAgent(false);
          setEditing(undefined);
        }}
        onCreated={async (created, task) => {
          setAgents((prev) =>
            prev.some((a) => a.id === created.id)
              ? prev.map((a) => (a.id === created.id ? created : a))
              : [...prev, created],
          );
          setEditing(undefined);
          setCreatingAgent(false);
          setMenu(false);
          setSelectedAgentId(created.id);
          setTab("chat");
          if (task) {
            try {
              await api.sendMessage(created.id, task);
            } catch (e) {
              setPendingDraft({ id: created.id, task });
              setActionError(
                "Bud created. Could not confirm the first task. Check Runs before resending. " +
                  errMsg(e),
              );
            }
          }
        }}
      />
    );
  }

  return (
    <div className="studio flex h-dvh w-screen overflow-hidden bg-shell text-ink">
      {/* Left Sidebar */}
      {menu && (
        <button
          aria-label="Close navigation"
          onClick={() => setMenu(false)}
          className="fixed inset-0 z-40 bg-black/30 md:hidden"
        />
      )}
      <aside
        className={`${menu ? "flex" : "hidden"} fixed inset-y-0 left-0 z-50 w-68 shrink-0 flex-col overflow-y-auto border-r border-black/[0.08] bg-shell md:static md:flex`}
        onClick={(e) => {
          if ((e.target as Element).closest("nav button, button[data-agent]"))
            setMenu(false);
        }}
      >
        <div className="flex items-center justify-between px-4 pt-4 pb-2">
          <div className="flex items-center gap-2">
            <div className="wordmark">
              <img width="30" alt="" src="/openbud.webp" />
              OpenBud
            </div>
          </div>

          {(routines.length > 0 || runtime?.killSwitchPaused) && (
            <button
              onClick={() => void handleToggleKillSwitch()}
              className={`inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium transition ${
                runtime?.killSwitchPaused
                  ? "bg-rose-100 text-rose-700 hover:bg-rose-200"
                  : "bg-emerald-50 text-emerald-700 hover:bg-emerald-100"
              }`}
              title="Pause or resume all routines"
              aria-label={
                runtime?.killSwitchPaused ? "Resume routines" : "Pause routines"
              }
              aria-pressed={!!runtime?.killSwitchPaused}
            >
              {runtime?.killSwitchPaused ? (
                <>
                  <PlayCircle className="h-3.5 w-3.5" /> Resume
                </>
              ) : (
                <>
                  <PauseCircle className="h-3.5 w-3.5" /> Pause
                </>
              )}
            </button>
          )}
        </div>

        <div className="px-3 py-2">
          <div className="flex items-center gap-2 rounded-xl border border-black/[0.07] bg-surface px-2.5 py-1.5">
            <Search className="h-3.5 w-3.5 text-neutral-400" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search Buds"
              aria-label="Search Buds"
              className="w-full bg-transparent text-xs text-neutral-800 placeholder:text-neutral-400 focus:outline-none"
            />
          </div>
        </div>

        <nav className="grid gap-0.5 px-3 py-2" aria-label="Primary">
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
            Buds
          </span>
          <button
            onClick={() => setCreatingAgent(!creatingAgent)}
            className="new-bud"
            title="New Bud"
            aria-label="Create a new Bud"
            aria-expanded={creatingAgent}
          >
            <Plus className="h-3.5 w-3.5" /> New Bud
          </button>
        </div>

        <div className="flex-1 space-y-1 px-2.5 py-1">
          {filteredAgents.map((agent) => {
            const active = tab === "chat" && agent.id === selectedAgent?.id;
            const isWorking = runs.some(
              (r) => r.agentId === agent.id && ACTIVE_STATUSES.has(r.status),
            );
            const pendingApprovals = approvals.filter(
              (a) => a.agentId === agent.id && a.status === "pending",
            ).length;
            return (
              <button
                data-agent
                key={agent.id}
                onClick={() => {
                  setSelectedAgentId(agent.id);
                  setTab("chat");
                }}
                className={`flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left transition ${
                  active
                    ? "border border-black/[0.06] bg-surface shadow-xs"
                    : "hover:bg-black/[0.035]"
                }`}
                aria-current={active ? "true" : undefined}
              >
                <BudAvatar {...agent} />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between gap-1">
                    <span className="truncate text-[13px] font-semibold text-ink">
                      {agent.name}
                    </span>
                    <span className="flex shrink-0 items-center gap-1">
                      {isWorking && !pendingApprovals && (
                        <span
                          className="h-2 w-2 animate-pulse rounded-full bg-blue-500"
                          title="Working"
                        />
                      )}
                      {pendingApprovals > 0 && (
                        <span
                          className="h-2 w-2 rounded-full bg-amber-500"
                          title={`${pendingApprovals} request(s) pending`}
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
              No agents yet — create your first one with + above.
            </p>
          )}
        </div>
        <button
          className="mx-3 my-3 flex items-center gap-3 rounded-lg p-3 text-xs font-medium text-neutral-600 hover:bg-black/5"
          onClick={() => {
            localStorage.setItem("openbud.theme", dark ? "light" : "dark");
            setDark(!dark);
          }}
        >
          {dark ? <Sun size={16} /> : <Moon size={16} />} Use{" "}
          {dark ? "light" : "dark"} mode
        </button>
      </aside>

      {/* Main column */}
      <div className="desk flex min-w-0 flex-1 flex-col">
        <button
          className="flex items-center gap-2 px-4 py-3 text-sm font-semibold md:hidden"
          onClick={() => setMenu(true)}
          aria-expanded={menu}
        >
          <Menu size={18} /> <img alt="" width="22" src="/openbud.webp" />{" "}
          OpenBud
        </button>
        {!connected && !loading && (
          <div
            role="status"
            className="bg-amber-50 px-4 py-2 text-xs text-amber-900"
          >
            Reconnecting to OpenBud… Activity may be out of date.
          </div>
        )}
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
          <div
            role="status"
            className="flex flex-1 items-center justify-center"
          >
            <p className="text-sm text-neutral-400">Loading OpenBud…</p>
          </div>
        ) : (
          <>
            {tab === "chat" && selectedAgent && (
              <div className="flex min-h-0 flex-1">
                <ChatThread
                  key={selectedAgent.id}
                  failedFirstTask={
                    pendingDraft?.id === selectedAgent.id
                      ? pendingDraft.task
                      : undefined
                  }
                  onDraftReceived={() => setPendingDraft(undefined)}
                  agent={selectedAgent}
                  messages={messages.filter(
                    (m) => m.agentId === selectedAgent.id,
                  )}
                  runtime={runtime}
                  inspectorOpen={inspectorOpen}
                  onToggleInspector={() => {
                    showHistory(false);
                    setInspectorOpen((v) => !v);
                  }}
                  onOverview={() => {
                    showHistory(false);
                    setInspectorOpen(true);
                    requestAnimationFrame(() =>
                      document.getElementById("Bud-details")?.scrollTo(0, 0),
                    );
                  }}
                  onPickModel={async (model) => {
                    const {
                      id,
                      name,
                      role,
                      avatarEmoji,
                      avatarColor,
                      systemPrompt,
                      workspacePath,
                    } = selectedAgent;
                    const updated = await api.editAgent(id, {
                      name,
                      role,
                      avatarEmoji,
                      avatarColor,
                      systemPrompt,
                      workspacePath,
                      model: model || undefined,
                    });
                    setAgents((prev) =>
                      prev.map((a) => (a.id === id ? updated : a)),
                    );
                  }}
                  onSendMessage={handleSendMessage}
                  onResolveApproval={handleResolveApproval}
                  onHistory={() => {
                    setInspectorOpen(true);
                    showHistory(true);
                  }}
                  activeRun={activeRun}
                  onOpenBackground={
                    runs.some(
                      (r) =>
                        r.agentId === selectedAgent.id &&
                        r.kind !== "chat" &&
                        ACTIVE_STATUSES.has(r.status),
                    )
                      ? () => setTab("runs")
                      : undefined
                  }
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
                      messages={messages.filter(
                        (m) => m.agentId === selectedAgent.id,
                      )}
                      historyOpen={historyOpen}
                      showHistory={showHistory}
                      key={selectedAgent.id}
                      onEdit={() => setEditing(selectedAgent)}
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
                Create a Bud to get started.
              </div>
            )}

            {tab === "tasks" && (
              <TasksFeedView
                runs={runs}
                routines={routines}
                approvals={approvals}
                paused={!!runtime?.killSwitchPaused}
                onRuns={() => setTab("runs")}
                onSchedule={() => {
                  setTab("chat");
                  showHistory(false);
                  setInspectorOpen(true);
                  requestAnimationFrame(() =>
                    document
                      .querySelector('[aria-label="Routines"]')
                      ?.scrollIntoView({ block: "center" }),
                  );
                }}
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
                liveEvents={runEvents}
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
                agents={agents}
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
      className={`relative flex items-center gap-3 rounded-lg px-3 py-2 text-[13px] font-medium transition ${
        active
          ? "bg-selection text-brand"
          : "text-neutral-500 hover:bg-black/[0.04]"
      }`}
      aria-pressed={active}
    >
      {icon}
      <span>{label}</span>
      {badge !== undefined && badge > 0 && (
        <span className="absolute right-2 flex h-3.5 min-w-3.5 items-center justify-center rounded-full bg-[#3B82F6] px-1 text-[9px] font-bold text-white">
          {badge}
          <span className="sr-only"> active</span>
        </span>
      )}
    </button>
  );
}
