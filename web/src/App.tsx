import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  Brain,
  CheckSquare,
  MessageSquare,
  PauseCircle,
  PlayCircle,
  Plug,
  Plus,
  Search,
} from "lucide-react";
import { api, ensureApiToken } from "./api";
import { ChatThread } from "./components/ChatThread";
import { InspectorPane } from "./components/InspectorPane";
import { AuditView, ConnectorsView, MemoryView } from "./components/SecondaryViews";
import { TasksFeedView } from "./components/TasksFeedView";
import type {
  Agent,
  AuditLog,
  Connector,
  Goal,
  MemoryFile,
  Message,
  Routine,
  RuntimeStatus,
  TaskItem,
} from "./types";

type NavTab = "chat" | "tasks" | "memory" | "connectors" | "audit";

export default function App() {
  const [tab, setTab] = useState<NavTab>("chat");
  const [agents, setAgents] = useState<Agent[]>([]);
  const [selectedAgentId, setSelectedAgentId] = useState<string>("");
  const [messages, setMessages] = useState<Message[]>([]);
  const [goals, setGoals] = useState<Goal[]>([]);
  const [routines, setRoutines] = useState<Routine[]>([]);
  const [tasks, setTasks] = useState<TaskItem[]>([]);
  const [connectors, setConnectors] = useState<Connector[]>([]);
  const [memoryFiles, setMemoryFiles] = useState<MemoryFile[]>([]);
  const [auditLogs, setAuditLogs] = useState<AuditLog[]>([]);
  const [runtime, setRuntime] = useState<RuntimeStatus | null>(null);

  const [search, setSearch] = useState("");
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [creatingAgent, setCreatingAgent] = useState(false);
  const [newName, setNewName] = useState("");
  const [newRole, setNewRole] = useState("");
  const [newEmoji, setNewEmoji] = useState("🤖");

  const loadAll = useCallback(async () => {
    const [a, t, c, m, l, h] = await Promise.all([
      api.listAgents(),
      api.listTasks(),
      api.listConnectors(),
      api.listMemory(),
      api.listAudit(),
      api.health(),
    ]);
    setAgents(a);
    setTasks(t);
    setConnectors(c);
    setMemoryFiles(m);
    setAuditLogs(l);
    setRuntime(h);
    setSelectedAgentId((prev) => prev || a[0]?.id || "");
  }, []);

  const loadAgentDetails = useCallback(async (agentId: string) => {
    if (!agentId) return;
    const [msgs, g, r] = await Promise.all([
      api.listMessages(agentId),
      api.listGoals(agentId),
      api.listRoutines(agentId),
    ]);
    setMessages(msgs);
    setGoals(g);
    setRoutines(r);
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  useEffect(() => {
    if (selectedAgentId) {
      void loadAgentDetails(selectedAgentId);
      void api.markAgentRead(selectedAgentId);
    }
  }, [selectedAgentId, loadAgentDetails]);

  // Live SSE updates from OpenBud Rust core
  useEffect(() => {
    let es: EventSource | null = null;
    let cancelled = false;
    void (async () => {
      let url = "/api/events";
      try {
        const token = await ensureApiToken();
        url = `/api/events?token=${encodeURIComponent(token)}`;
      } catch {
        // Bootstrap failed; EventSource errors will surface in the UI rework.
      }
      if (cancelled) return;
      es = new EventSource(url);
      es.onmessage = (ev) => {
      try {
        const parsed = JSON.parse(ev.data) as { type: string; data: unknown };
        if (parsed.type === "agentUpdated") {
          const updated = parsed.data as Agent;
          setAgents((prev) => {
            const exists = prev.some((a) => a.id === updated.id);
            return exists
              ? prev.map((a) => (a.id === updated.id ? updated : a))
              : [...prev, updated];
          });
        } else if (parsed.type === "messageCreated") {
          const msg = parsed.data as Message;
          if (msg.agentId === selectedAgentId) {
            setMessages((prev) => (prev.some((m) => m.id === msg.id) ? prev : [...prev, msg]));
          }
        } else if (parsed.type === "taskUpdated") {
          const task = parsed.data as TaskItem;
          setTasks((prev) => {
            const exists = prev.some((t) => t.id === task.id);
            return exists ? prev.map((t) => (t.id === task.id ? task : t)) : [task, ...prev];
          });
        } else if (parsed.type === "routineUpdated") {
          const r = parsed.data as Routine;
          if (r.agentId === selectedAgentId) {
            setRoutines((prev) => prev.map((x) => (x.id === r.id ? r : x)));
          }
        } else if (parsed.type === "runtimeStatusChanged") {
          setRuntime(parsed.data as RuntimeStatus);
        } else if (parsed.type === "auditLogged") {
          const log = parsed.data as AuditLog;
          setAuditLogs((prev) => [log, ...prev].slice(0, 100));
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
  }, [selectedAgentId]);

  const selectedAgent = agents.find((a) => a.id === selectedAgentId) ?? agents[0];
  const filteredAgents = agents.filter(
    (a) =>
      a.name.toLowerCase().includes(search.toLowerCase()) ||
      a.role.toLowerCase().includes(search.toLowerCase())
  );

  const pendingTaskCount = tasks.filter(
    (t) => t.bucket === "needs_input" || t.bucket === "ready_for_review"
  ).length;

  const handleCreateAgent = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newName.trim() || !newRole.trim()) return;
    const created = await api.createAgent({
      name: newName.trim(),
      role: newRole.trim(),
      avatarEmoji: newEmoji || "🤖",
    });
    setNewName("");
    setNewRole("");
    setCreatingAgent(false);
    setSelectedAgentId(created.id);
    setTab("chat");
  };

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#FAF9F7] text-[#171717]">
      {/* Left Sidebar (GrokBot + Muse style) */}
      <aside className="flex w-72 shrink-0 flex-col border-r border-black/[0.06] bg-[#FAF9F7]">
        {/* Brand & Kill Switch */}
        <div className="flex items-center justify-between px-4 pt-4 pb-2">
          <div className="flex items-center gap-2">
            <div className="flex h-7 w-7 items-center justify-center rounded-xl bg-[#171717] text-xs font-bold text-white">
              OB
            </div>
            <span className="text-[15px] font-semibold tracking-tight">OpenBud</span>
          </div>

          <button
            onClick={() => void api.setKillSwitch(!(runtime?.killSwitchPaused ?? false))}
            className={`inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium transition ${
              runtime?.killSwitchPaused
                ? "bg-rose-100 text-rose-700 hover:bg-rose-200"
                : "bg-emerald-50 text-emerald-700 hover:bg-emerald-100"
            }`}
            title="Global kill switch for background routines"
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

        {/* Search */}
        <div className="px-3 py-2">
          <div className="flex items-center gap-2 rounded-xl border border-black/[0.07] bg-white px-2.5 py-1.5">
            <Search className="h-3.5 w-3.5 text-neutral-400" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search companions..."
              className="w-full bg-transparent text-xs text-neutral-800 placeholder:text-neutral-400 focus:outline-none"
            />
          </div>
        </div>

        {/* Primary Nav */}
        <nav className="grid grid-cols-5 gap-1 px-3 pb-2">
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
            active={tab === "connectors"}
            onClick={() => setTab("connectors")}
            icon={<Plug className="h-3.5 w-3.5" />}
            label="Tools"
          />
          <NavButton
            active={tab === "audit"}
            onClick={() => setTab("audit")}
            icon={<Activity className="h-3.5 w-3.5" />}
            label="Audit"
          />
        </nav>

        {/* Companion List */}
        <div className="flex items-center justify-between px-4 pt-2 pb-1">
          <span className="text-[11px] font-semibold uppercase tracking-wider text-neutral-400">
            Companions
          </span>
          <button
            onClick={() => setCreatingAgent(!creatingAgent)}
            className="rounded-md p-1 text-neutral-500 hover:bg-black/5 hover:text-neutral-900"
            title="New companion"
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
        </div>

        {creatingAgent && (
          <form
            onSubmit={handleCreateAgent}
            className="mx-3 mb-2 rounded-xl border border-black/[0.08] bg-white p-3 space-y-2 shadow-xs"
          >
            <div className="flex gap-1.5">
              <input
                value={newEmoji}
                onChange={(e) => setNewEmoji(e.target.value)}
                className="w-10 rounded-lg border border-black/10 text-center text-sm"
                maxLength={2}
              />
              <input
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                placeholder="Companion name"
                className="flex-1 rounded-lg border border-black/10 px-2.5 py-1 text-xs focus:outline-none"
              />
            </div>
            <input
              value={newRole}
              onChange={(e) => setNewRole(e.target.value)}
              placeholder="Role / goal..."
              className="w-full rounded-lg border border-black/10 px-2.5 py-1 text-xs focus:outline-none"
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

        <div className="flex-1 overflow-y-auto px-2.5 py-1 space-y-1">
          {filteredAgents.map((agent) => {
            const active = tab === "chat" && agent.id === selectedAgent?.id;
            return (
              <button
                key={agent.id}
                onClick={() => {
                  setSelectedAgentId(agent.id);
                  setTab("chat");
                }}
                className={`flex w-full items-center gap-3 rounded-2xl px-3 py-2.5 text-left transition ${
                  active
                    ? "bg-white shadow-xs border border-black/[0.06]"
                    : "hover:bg-black/[0.035]"
                }`}
              >
                <div
                  className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full text-lg"
                  style={{ backgroundColor: `${agent.avatarColor}22`, color: agent.avatarColor }}
                >
                  {agent.avatarEmoji}
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between gap-1">
                    <span className="truncate text-[13px] font-semibold text-[#171717]">
                      {agent.name}
                    </span>
                    {(agent.unreadCount > 0 || agent.status === "needs_input") && (
                      <span className="h-2 w-2 shrink-0 rounded-full bg-[#3B82F6]" />
                    )}
                  </div>
                  <p className="truncate text-[11px] text-neutral-500">
                    {agent.lastMessagePreview || agent.role}
                  </p>
                </div>
              </button>
            );
          })}
        </div>
      </aside>

      {/* Main Content */}
      {tab === "chat" && selectedAgent && (
        <>
          <ChatThread
            agent={selectedAgent}
            messages={messages}
            runtime={runtime}
            inspectorOpen={inspectorOpen}
            onToggleInspector={() => setInspectorOpen((v) => !v)}
            onSendMessage={async (content) => {
              await api.sendMessage(selectedAgent.id, content);
            }}
            onResolveApproval={async (approvalId, approved) => {
              await api.resolveApproval(approvalId, approved);
              await loadAgentDetails(selectedAgent.id);
            }}
            onTriggerDream={async () => {
              const file = await api.triggerDream();
              setMemoryFiles((prev) => prev.map((f) => (f.name === file.name ? file : f)));
            }}
          />
          {inspectorOpen && (
            <InspectorPane
              agent={selectedAgent}
              goals={goals}
              routines={routines}
              runtime={runtime}
              onToggleRoutine={async (id, enabled) => {
                await api.toggleRoutine(id, enabled);
              }}
              onRunRoutineNow={async (id) => {
                await api.runRoutineNow(id);
              }}
              onCreateRoutine={async (data) => {
                const created = await api.createRoutine(data);
                setRoutines((prev) => [...prev, created]);
              }}
              onCreateGoal={async (data) => {
                const created = await api.createGoal(data);
                setGoals((prev) => [created, ...prev]);
              }}
            />
          )}
        </>
      )}

      {tab === "tasks" && (
        <TasksFeedView
          tasks={tasks}
          agents={agents}
          onOpenAgent={(agentId) => {
            setSelectedAgentId(agentId);
            setTab("chat");
          }}
          onResolveTask={async (taskId) => {
            await api.updateTaskBucket(taskId, "resolved");
          }}
        />
      )}

      {tab === "memory" && (
        <MemoryView
          files={memoryFiles}
          onSaveFile={async (name, content) => {
            const updated = await api.writeMemory(name, content);
            setMemoryFiles((prev) => prev.map((f) => (f.name === updated.name ? updated : f)));
          }}
          onTriggerDream={async () => {
            const updated = await api.triggerDream();
            setMemoryFiles((prev) => prev.map((f) => (f.name === updated.name ? updated : f)));
          }}
        />
      )}

      {tab === "connectors" && (
        <ConnectorsView
          connectors={connectors}
          onToggle={async (id, enabled) => {
            const updated = await api.toggleConnector(id, enabled);
            if (updated) {
              setConnectors((prev) => prev.map((c) => (c.id === updated.id ? updated : c)));
            }
          }}
        />
      )}

      {tab === "audit" && <AuditView logs={auditLogs} />}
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
          ? "bg-white text-[#171717] shadow-2xs border border-black/[0.06]"
          : "text-neutral-500 hover:bg-black/[0.04]"
      }`}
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
