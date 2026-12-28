import { History } from "./History";
import { BudAvatar } from "./BudAvatar";
import { BudControls } from "./BudControls";
import { useState } from "react";
import {
  Clock,
  Pause,
  Play,
  Plus,
  Terminal,
  X,
  Zap,
  Pencil,
  History as HistoryIcon,
  LayoutGrid,
  Target,
  CalendarClock,
} from "lucide-react";
import type { CreateRoutineData } from "../api";
import type { Agent, Goal, Routine, RuntimeStatus, Message } from "../types";

interface Props {
  agent: Agent;
  messages: Message[];
  historyOpen: boolean;
  showHistory: (open: boolean) => void;
  goals: Goal[];
  routines: Routine[];
  runtime: RuntimeStatus | null;
  onToggleRoutine: (id: string, enabled: boolean) => Promise<void>;
  onRunRoutineNow: (id: string) => Promise<void>;
  onFireTrigger: (id: string) => Promise<void>;
  onCreateRoutine: (data: CreateRoutineData) => Promise<void>;
  onCreateGoal: (data: {
    agentId: string;
    title: string;
    targetMetric: string;
  }) => Promise<void>;
  onUpdateGoalProgress: (goalId: string, progress: number) => Promise<void>;
  onEdit: () => void;
  onClose: () => void;
}

const COMMON_TIMEZONES = [
  "UTC",
  "Europe/London",
  "Europe/Berlin",
  "America/New_York",
  "America/Chicago",
  "America/Los_Angeles",
  "Asia/Tokyo",
  "Africa/Lagos",
  "Australia/Sydney",
];

function formatWhen(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString();
}

export function InspectorPane({
  agent,
  messages,
  historyOpen,
  showHistory,
  goals,
  routines,
  runtime,
  onToggleRoutine,
  onRunRoutineNow,
  onFireTrigger,
  onCreateRoutine,
  onCreateGoal,
  onUpdateGoalProgress,
  onEdit,
  onClose,
}: Props) {
  const [addingGoal, setAddingGoal] = useState(false);
  const [goalTitle, setGoalTitle] = useState("");
  const [goalMetric, setGoalMetric] = useState("");

  const [addingRoutine, setAddingRoutine] = useState(false);
  const [routineTitle, setRoutineTitle] = useState("");
  const [routineKind, setRoutineKind] = useState<"interval" | "daily">(
    "interval",
  );
  const [routineInterval, setRoutineInterval] = useState(3600);
  const [routineTime, setRoutineTime] = useState("08:00");
  const [routineTz, setRoutineTz] = useState("UTC");
  const [routinePrompt, setRoutinePrompt] = useState("");

  const submitGoal = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!goalTitle.trim()) return;
    await onCreateGoal({
      agentId: agent.id,
      title: goalTitle.trim(),
      targetMetric: goalMetric.trim() || "Ongoing",
    });
    setGoalTitle("");
    setGoalMetric("");
    setAddingGoal(false);
  };

  const submitRoutine = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!routineTitle.trim() || !routinePrompt.trim()) return;
    const label =
      routineKind === "daily"
        ? `Daily at ${routineTime} (${routineTz || "UTC"})`
        : routineInterval % 3600 === 0
          ? `Every ${routineInterval / 3600} hour${routineInterval === 3600 ? "" : "s"}`
          : `Every ${routineInterval} seconds`;
    await onCreateRoutine({
      agentId: agent.id,
      title: routineTitle.trim(),
      scheduleLabel: label,
      intervalSeconds: Math.max(60, routineInterval),
      prompt: routinePrompt.trim(),
      scheduleKind: routineKind,
      scheduleTime: routineKind === "daily" ? routineTime : undefined,
      timezone: routineKind === "daily" ? routineTz || "UTC" : undefined,
    });
    setRoutineTitle("");
    setRoutinePrompt("");
    setAddingRoutine(false);
  };

  const commitProgress = (goalId: string, value: number) => {
    void onUpdateGoalProgress(goalId, value);
  };

  return (
    <aside
      id="Bud-details"
      tabIndex={-1}
      aria-label="Bud details"
      className="fixed inset-y-0 right-0 z-40 flex w-80 max-w-full shrink-0 flex-col gap-5 overflow-y-auto border-l border-black/[0.06] bg-shell p-4 lg:static lg:z-auto"
    >
      <div className="bud-profile">
        <button
          className="close-detail"
          onClick={onClose}
          aria-label="Close Bud details"
        >
          <X size={17} />
        </button>
        <BudAvatar {...agent} size={68} />
        <h2>{agent.name}</h2>
        <p>{agent.role}</p>
        <button className="edit-detail" onClick={onEdit}>
          <Pencil size={13} />
          Edit Bud
        </button>
      </div>
      <div className="detail-switch" role="group" aria-label="Bud panel">
        <button aria-pressed={!historyOpen} onClick={() => showHistory(false)}>
          <LayoutGrid size={15} />
          Overview
        </button>
        <button
          aria-pressed={historyOpen}
          onClick={() => showHistory(true)}
          title="Search this chat (Ctrl or ⌘ K)"
        >
          <HistoryIcon size={15} />
          History
        </button>
      </div>
      <div hidden={!historyOpen}>
        {historyOpen && (
          <History messages={messages} name={agent.name} onClose={onClose} />
        )}
      </div>
      <div className="detail-overview" hidden={historyOpen}>
        <BudControls key={agent.id} id={agent.id} name={agent.name} />
        {/* Goals */}
        <section aria-label="Goals">
          <div className="mb-2 flex items-center justify-between px-1">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-neutral-400">
              <Target size={16} /> Goals
            </h3>
            <button
              onClick={() => setAddingGoal(!addingGoal)}
              className="rounded-md p-1 text-neutral-500 hover:bg-black/5 hover:text-neutral-900"
              aria-label="Add goal"
              title="Add goal"
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
          </div>

          {addingGoal && (
            <form
              onSubmit={(e) => void submitGoal(e)}
              className="mb-2 space-y-1.5 rounded-xl border border-black/[0.08] bg-surface p-2.5"
            >
              <input
                value={goalTitle}
                onChange={(e) => setGoalTitle(e.target.value)}
                placeholder="Goal title"
                aria-label="Goal title"
                className="w-full rounded-lg border border-black/10 px-2 py-1.5 text-xs focus:border-black/25 focus:outline-none"
              />
              <input
                value={goalMetric}
                onChange={(e) => setGoalMetric(e.target.value)}
                placeholder="Target metric (optional)"
                aria-label="Goal target metric"
                className="w-full rounded-lg border border-black/10 px-2 py-1.5 text-xs focus:border-black/25 focus:outline-none"
              />
              <button
                type="submit"
                className="w-full rounded-lg bg-action px-2 py-1.5 text-xs font-medium text-white hover:bg-neutral-800"
              >
                Add goal
              </button>
            </form>
          )}

          <div className="space-y-2">
            {goals.map((g) => (
              <div
                key={g.id}
                className="rounded-xl border border-black/[0.06] bg-surface px-3 py-2.5 shadow-2xs"
              >
                <div className="flex items-start justify-between gap-2">
                  <p className="text-xs font-medium text-neutral-800">
                    {g.title}
                  </p>
                  <span className="shrink-0 text-[11px] font-medium text-neutral-500">
                    {g.progress}%
                  </span>
                </div>
                <p className="mt-0.5 text-[11px] text-neutral-400">
                  {g.targetMetric}
                </p>
                <div
                  className="mt-2 h-1.5 overflow-hidden rounded-full bg-black/[0.06]"
                  role="progressbar"
                  aria-valuenow={g.progress}
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-label={`${g.title} progress`}
                >
                  <div
                    className="h-full rounded-full bg-[#7C5CFF] transition-all"
                    style={{
                      width: `${Math.min(100, Math.max(0, g.progress))}%`,
                    }}
                  />
                </div>
                <label className="mt-2 flex items-center gap-2 text-[10px] text-neutral-400">
                  Adjust
                  <input
                    key={g.progress}
                    type="range"
                    min={0}
                    max={100}
                    defaultValue={g.progress}
                    className="w-full accent-[#7C5CFF]"
                    aria-label={`Set progress for ${g.title}`}
                    onMouseUp={(e) =>
                      commitProgress(g.id, Number(e.currentTarget.value))
                    }
                    onTouchEnd={(e) =>
                      commitProgress(g.id, Number(e.currentTarget.value))
                    }
                    onBlur={(e) =>
                      commitProgress(g.id, Number(e.currentTarget.value))
                    }
                  />
                </label>
              </div>
            ))}
          </div>
        </section>

        {/* Routines */}
        <section aria-label="Routines">
          <div className="mb-2 flex items-center justify-between px-1">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-neutral-400">
              <CalendarClock size={16} /> Routines
            </h3>
            <button
              onClick={() => setAddingRoutine(!addingRoutine)}
              className="rounded-md p-1 text-neutral-500 hover:bg-black/5 hover:text-neutral-900"
              aria-label="Add routine"
              title="Add routine"
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
          </div>

          {addingRoutine && (
            <form
              onSubmit={(e) => void submitRoutine(e)}
              className="mb-2 space-y-1.5 rounded-xl border border-black/[0.08] bg-surface p-2.5"
            >
              <input
                value={routineTitle}
                onChange={(e) => setRoutineTitle(e.target.value)}
                placeholder="Routine title"
                aria-label="Routine title"
                className="w-full rounded-lg border border-black/10 px-2 py-1.5 text-xs focus:border-black/25 focus:outline-none"
              />
              <select
                value={routineKind}
                onChange={(e) =>
                  setRoutineKind(e.target.value as "interval" | "daily")
                }
                aria-label="Schedule type"
                className="w-full rounded-lg border border-black/10 bg-surface px-2 py-1.5 text-xs focus:border-black/25 focus:outline-none"
              >
                <option value="interval">Repeat every interval</option>
                <option value="daily">Daily at a time</option>
              </select>
              {routineKind === "interval" ? (
                <label className="flex items-center gap-2 text-[11px] text-neutral-500">
                  Every
                  <input
                    type="number"
                    min={60}
                    step={60}
                    value={routineInterval}
                    onChange={(e) => setRoutineInterval(Number(e.target.value))}
                    aria-label="Interval in seconds"
                    className="w-24 rounded-lg border border-black/10 px-2 py-1.5 text-xs focus:border-black/25 focus:outline-none"
                  />
                  seconds
                </label>
              ) : (
                <div className="flex items-center gap-2">
                  <input
                    type="time"
                    value={routineTime}
                    onChange={(e) => setRoutineTime(e.target.value)}
                    aria-label="Daily run time"
                    className="rounded-lg border border-black/10 px-2 py-1.5 text-xs focus:border-black/25 focus:outline-none"
                  />
                  <input
                    value={routineTz}
                    onChange={(e) => setRoutineTz(e.target.value)}
                    list="tz-list"
                    placeholder="Timezone (IANA)"
                    aria-label="Timezone"
                    className="w-full rounded-lg border border-black/10 px-2 py-1.5 text-xs focus:border-black/25 focus:outline-none"
                  />
                  <datalist id="tz-list">
                    {COMMON_TIMEZONES.map((tz) => (
                      <option key={tz} value={tz} />
                    ))}
                  </datalist>
                </div>
              )}
              <textarea
                value={routinePrompt}
                onChange={(e) => setRoutinePrompt(e.target.value)}
                placeholder="What should the Bud do on each run?"
                aria-label="Routine prompt"
                rows={3}
                className="w-full rounded-lg border border-black/10 px-2 py-1.5 text-xs focus:border-black/25 focus:outline-none"
              />
              <button
                type="submit"
                className="w-full rounded-lg bg-action px-2 py-1.5 text-xs font-medium text-white hover:bg-neutral-800"
              >
                Add routine
              </button>
            </form>
          )}

          <div className="space-y-2">
            {[...routines]
              .sort(
                (a, b) =>
                  Number(b.enabled) - Number(a.enabled) ||
                  Date.parse(a.nextRunAt) - Date.parse(b.nextRunAt),
              )
              .map((r) => (
                <div
                  key={r.id}
                  className={`rounded-xl border border-black/[0.06] bg-surface px-3 py-2.5 shadow-2xs ${
                    r.enabled ? "" : "opacity-60"
                  }`}
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <p className="truncate text-xs font-medium text-neutral-800">
                        {r.title}
                      </p>
                      <p className="mt-0.5 flex items-center gap-1 text-[11px] text-neutral-400">
                        <Clock className="h-3 w-3" />
                        {r.scheduleLabel} ·{" "}
                        {r.enabled && !runtime?.killSwitchPaused
                          ? "Next " + formatWhen(r.nextRunAt)
                          : "Paused"}
                      </p>
                      {r.attempts > 0 && (
                        <p className="mt-0.5 text-[11px] font-medium text-amber-700">
                          retry {r.attempts}/3
                        </p>
                      )}
                      {r.lastError && (
                        <p
                          className="mt-0.5 truncate text-[11px] text-rose-600"
                          title={r.lastError}
                        >
                          Last error: {r.lastError}
                        </p>
                      )}
                    </div>
                    <div className="flex shrink-0 items-center gap-0.5">
                      <button
                        onClick={() => void onRunRoutineNow(r.id)}
                        className="rounded-md p-1 text-neutral-500 hover:bg-black/5 hover:text-neutral-900"
                        title="Run now (advances schedule on completion)"
                        aria-label={`Run routine ${r.title} now`}
                      >
                        <Play className="h-3.5 w-3.5" />
                      </button>
                      <button
                        onClick={() => void onFireTrigger(r.id)}
                        className="rounded-md p-1 text-neutral-500 hover:bg-black/5 hover:text-neutral-900"
                        title="Fire immediately as a trigger (schedule unchanged)"
                        aria-label={`Fire trigger for routine ${r.title}`}
                      >
                        <Zap className="h-3.5 w-3.5" />
                      </button>
                      <button
                        onClick={() => void onToggleRoutine(r.id, !r.enabled)}
                        className={`rounded-md p-1 ${
                          r.enabled
                            ? "text-emerald-600 hover:bg-emerald-50"
                            : "text-neutral-400 hover:bg-neutral-100"
                        }`}
                        title={r.enabled ? "Pause routine" : "Resume routine"}
                        aria-label={`${r.enabled ? "Pause" : "Resume"} routine ${r.title}`}
                        aria-pressed={r.enabled}
                      >
                        {r.enabled ? <Pause size={14} /> : <Play size={14} />}
                      </button>
                    </div>
                  </div>
                </div>
              ))}
          </div>
        </section>
        <details className="tech">
          <summary>Runtime details</summary>
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-neutral-400">
              {agent.name}&apos;s Runtime
            </span>
            <span
              className={`h-2 w-2 rounded-full ${
                runtime?.opencodeConnected ? "bg-emerald-500" : "bg-rose-400"
              }`}
              role="img"
              aria-label={
                runtime?.opencodeConnected
                  ? "OpenCode connected"
                  : "OpenCode unreachable"
              }
            />
          </div>
          <div className="mt-2.5 space-y-1 rounded-xl border border-black/[0.04] bg-shell p-3 font-mono text-[11px] text-neutral-600">
            <div className="flex items-center gap-1.5 font-medium text-neutral-800">
              <Terminal className="h-3.5 w-3.5 text-brand" />
              <span>{runtime?.opencodeUrl ?? "Unavailable"}</span>
            </div>
            <div className="truncate text-neutral-500">
              version: {runtime?.opencodeVersion ?? "unknown"}
            </div>
            <div className="truncate text-neutral-500">
              session: {agent.opencodeSessionId ?? "Starts on first request"}
            </div>
            <div className="truncate text-neutral-500">
              workspace: {agent.workspacePath}
            </div>
            {agent.model && (
              <div className="truncate text-neutral-500">
                model: {agent.model}
              </div>
            )}
          </div>
        </details>
      </div>
    </aside>
  );
}
