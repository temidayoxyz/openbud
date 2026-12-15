import { useState } from "react";
import { Clock, Pause, Play, Plus, Target, Terminal } from "lucide-react";
import type { Agent, Goal, Routine, RuntimeStatus } from "../types";

interface Props {
  agent: Agent;
  goals: Goal[];
  routines: Routine[];
  runtime: RuntimeStatus | null;
  onToggleRoutine: (id: string, enabled: boolean) => Promise<void>;
  onRunRoutineNow: (id: string) => Promise<void>;
  onCreateRoutine: (data: {
    agentId: string;
    title: string;
    scheduleLabel: string;
    intervalSeconds: number;
    prompt: string;
  }) => Promise<void>;
  onCreateGoal: (data: { agentId: string; title: string; targetMetric: string }) => Promise<void>;
}

export function InspectorPane({
  agent,
  goals,
  routines,
  runtime,
  onToggleRoutine,
  onRunRoutineNow,
  onCreateRoutine,
  onCreateGoal,
}: Props) {
  const [addingGoal, setAddingGoal] = useState(false);
  const [goalTitle, setGoalTitle] = useState("");
  const [goalMetric, setGoalMetric] = useState("");

  const [addingRoutine, setAddingRoutine] = useState(false);
  const [routineTitle, setRoutineTitle] = useState("");
  const [routineSchedule, setRoutineSchedule] = useState("Every 1 hour");
  const [routineInterval, setRoutineInterval] = useState(3600);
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
    await onCreateRoutine({
      agentId: agent.id,
      title: routineTitle.trim(),
      scheduleLabel: routineSchedule.trim() || "Custom",
      intervalSeconds: routineInterval,
      prompt: routinePrompt.trim(),
    });
    setRoutineTitle("");
    setRoutinePrompt("");
    setAddingRoutine(false);
  };

  return (
    <aside className="hidden lg:flex w-80 shrink-0 flex-col border-l border-black/[0.06] bg-[#FAF9F7] overflow-y-auto p-4 gap-5">
      {/* Agent's Screen / Runtime Preview (GrokBot style) */}
      <div className="rounded-2xl border border-black/[0.07] bg-white p-3.5 shadow-xs">
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-semibold uppercase tracking-wider text-neutral-400">
            {agent.name}&apos;s Runtime
          </span>
          <span
            className={`h-2 w-2 rounded-full ${
              runtime?.opencodeConnected ? "bg-emerald-500" : "bg-amber-400"
            }`}
          />
        </div>
        <div className="mt-2.5 rounded-xl bg-[#FAF9F7] p-3 font-mono text-[11px] text-neutral-600 space-y-1 border border-black/[0.04]">
          <div className="flex items-center gap-1.5 text-neutral-800 font-medium">
            <Terminal className="h-3.5 w-3.5 text-[#7C5CFF]" />
            <span>{runtime?.opencodeUrl ?? "http://127.0.0.1:4096"}</span>
          </div>
          <div className="truncate text-neutral-500">
            session: {agent.opencodeSessionId ?? "lazy-init on next turn"}
          </div>
          <div className="truncate text-neutral-500">
            workspace: {runtime?.workspaceDir ?? "."}
          </div>
        </div>
      </div>

      {/* Goals */}
      <div>
        <div className="mb-2 flex items-center justify-between px-1">
          <div className="flex items-center gap-1.5 text-xs font-semibold text-neutral-700">
            <Target className="h-3.5 w-3.5 text-[#7C5CFF]" />
            <span>Goals</span>
          </div>
          <button
            onClick={() => setAddingGoal(!addingGoal)}
            className="rounded-md p-1 text-neutral-500 hover:bg-black/5 hover:text-neutral-800"
            title="Add goal"
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
        </div>

        {addingGoal && (
          <form onSubmit={submitGoal} className="mb-2.5 rounded-xl border border-black/[0.08] bg-white p-3 space-y-2">
            <input
              value={goalTitle}
              onChange={(e) => setGoalTitle(e.target.value)}
              placeholder="Goal title..."
              className="w-full rounded-lg border border-black/10 px-2.5 py-1.5 text-xs focus:outline-none focus:border-black/30"
            />
            <input
              value={goalMetric}
              onChange={(e) => setGoalMetric(e.target.value)}
              placeholder="Target outcome (e.g. 0 failing tests)"
              className="w-full rounded-lg border border-black/10 px-2.5 py-1.5 text-xs focus:outline-none focus:border-black/30"
            />
            <div className="flex justify-end gap-1.5">
              <button
                type="button"
                onClick={() => setAddingGoal(false)}
                className="rounded-lg px-2.5 py-1 text-xs text-neutral-500 hover:bg-neutral-100"
              >
                Cancel
              </button>
              <button
                type="submit"
                className="rounded-lg bg-[#171717] px-2.5 py-1 text-xs font-medium text-white"
              >
                Save
              </button>
            </div>
          </form>
        )}

        <div className="space-y-2">
          {goals.length === 0 ? (
            <p className="px-1 text-xs text-neutral-400">No active goals yet.</p>
          ) : (
            goals.map((g) => (
              <div
                key={g.id}
                className="rounded-xl border border-black/[0.06] bg-white p-3"
              >
                <p className="text-xs font-medium text-neutral-800">{g.title}</p>
                <div className="mt-1.5 flex items-center justify-between text-[11px] text-neutral-500">
                  <span>{g.targetMetric}</span>
                  <span>{g.progress}%</span>
                </div>
                <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-neutral-100">
                  <div
                    className="h-full rounded-full bg-[#7C5CFF]"
                    style={{ width: `${Math.min(100, Math.max(0, g.progress))}%` }}
                  />
                </div>
              </div>
            ))
          )}
        </div>
      </div>

      {/* Routines (GrokBot style) */}
      <div>
        <div className="mb-2 flex items-center justify-between px-1">
          <div className="flex items-center gap-1.5 text-xs font-semibold text-neutral-700">
            <Clock className="h-3.5 w-3.5 text-emerald-600" />
            <span>Routines</span>
          </div>
          <button
            onClick={() => setAddingRoutine(!addingRoutine)}
            className="rounded-md p-1 text-neutral-500 hover:bg-black/5 hover:text-neutral-800"
            title="Add routine"
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
        </div>

        {addingRoutine && (
          <form onSubmit={submitRoutine} className="mb-2.5 rounded-xl border border-black/[0.08] bg-white p-3 space-y-2">
            <input
              value={routineTitle}
              onChange={(e) => setRoutineTitle(e.target.value)}
              placeholder="Routine title..."
              className="w-full rounded-lg border border-black/10 px-2.5 py-1.5 text-xs focus:outline-none"
            />
            <div className="flex gap-1.5">
              <input
                value={routineSchedule}
                onChange={(e) => setRoutineSchedule(e.target.value)}
                placeholder="Label (e.g. Every hour)"
                className="flex-1 rounded-lg border border-black/10 px-2.5 py-1.5 text-xs focus:outline-none"
              />
              <input
                type="number"
                min={60}
                value={routineInterval}
                onChange={(e) => setRoutineInterval(Number(e.target.value))}
                className="w-20 rounded-lg border border-black/10 px-2 py-1.5 text-xs focus:outline-none"
                title="Interval in seconds"
              />
            </div>
            <textarea
              rows={2}
              value={routinePrompt}
              onChange={(e) => setRoutinePrompt(e.target.value)}
              placeholder="What should the agent do when it wakes up?"
              className="w-full rounded-lg border border-black/10 px-2.5 py-1.5 text-xs focus:outline-none"
            />
            <div className="flex justify-end gap-1.5">
              <button
                type="button"
                onClick={() => setAddingRoutine(false)}
                className="rounded-lg px-2.5 py-1 text-xs text-neutral-500 hover:bg-neutral-100"
              >
                Cancel
              </button>
              <button
                type="submit"
                className="rounded-lg bg-[#171717] px-2.5 py-1 text-xs font-medium text-white"
              >
                Save
              </button>
            </div>
          </form>
        )}

        <div className="space-y-2">
          {routines.length === 0 ? (
            <p className="px-1 text-xs text-neutral-400">No routines scheduled.</p>
          ) : (
            routines.map((r) => (
              <div
                key={r.id}
                className="rounded-xl border border-black/[0.06] bg-white p-3"
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <p className="truncate text-xs font-medium text-neutral-800">{r.title}</p>
                    <p className="mt-0.5 text-[11px] text-neutral-500">
                      {r.enabled ? r.scheduleLabel : "Paused"}
                    </p>
                  </div>
                  <div className="flex items-center gap-1">
                    <button
                      onClick={() => void onRunRoutineNow(r.id)}
                      className="rounded-md p-1 text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900"
                      title="Run routine now"
                    >
                      <Play className="h-3 w-3" />
                    </button>
                    <button
                      onClick={() => void onToggleRoutine(r.id, !r.enabled)}
                      className={`rounded-md p-1 ${
                        r.enabled
                          ? "text-emerald-600 hover:bg-emerald-50"
                          : "text-neutral-400 hover:bg-neutral-100"
                      }`}
                      title={r.enabled ? "Pause routine" : "Resume routine"}
                    >
                      <Pause className="h-3 w-3" />
                    </button>
                  </div>
                </div>
              </div>
            ))
          )}
        </div>
      </div>
    </aside>
  );
}
