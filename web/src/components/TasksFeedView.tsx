import { BudAvatar } from "./BudAvatar";
import { CheckCircle2, CircleDot, Clock, ArrowRight } from "lucide-react";
import type { Agent, TaskItem, Run, Routine, ApprovalRequest } from "../types";

interface Props {
  tasks: TaskItem[];
  runs: Run[];
  routines: Routine[];
  approvals: ApprovalRequest[];
  paused: boolean;
  onRuns: () => void;
  onSchedule: () => void;
  agents: Agent[];
  onOpenAgent: (agentId: string) => void;
  onResolveTask: (taskId: string) => Promise<void>;
}

const BUCKETS: { key: string; label: string; badgeClass: string }[] = [
  {
    key: "needs_input",
    label: "Needs input",
    badgeClass: "text-amber-700 bg-amber-50",
  },
  {
    key: "ready_for_review",
    label: "Ready for review",
    badgeClass: "text-emerald-700 bg-emerald-50",
  },
  { key: "working", label: "Working", badgeClass: "text-blue-700 bg-blue-50" },
  {
    key: "resolved",
    label: "Resolved",
    badgeClass: "text-neutral-500 bg-neutral-100",
  },
];

export function TasksFeedView({
  tasks,
  runs,
  routines,
  approvals,
  paused,
  onRuns,
  onSchedule,
  agents,
  onOpenAgent,
  onResolveTask,
}: Props) {
  const agentMap = new Map(agents.map((a) => [a.id, a]));

  const active = runs.filter((r) =>
    ["running", "waiting_approval", "queued"].includes(r.status),
  );
  const pending = approvals.filter((a) => a.status === "pending");
  const scheduled = routines
    .filter((r) => r.enabled)
    .sort((a, b) => Date.parse(a.nextRunAt) - Date.parse(b.nextRunAt));
  return (
    <div className="workspace-page flex-1 overflow-y-auto px-4 py-5 sm:px-8 sm:py-8">
      <div className="mx-auto max-w-3xl">
        <div className="mb-6">
          <h1>Tasks</h1>
          <p className="mt-1 text-sm text-neutral-500">
            Approvals, reminders and upcoming routines across your Buds.
          </p>
        </div>
        <div className="space-y-6">
          {pending.length > 0 && (
            <section>
              <h2>Awaiting approval</h2>
              {pending.map((a) => (
                <button
                  className="queue-item"
                  key={a.id}
                  onClick={() => onOpenAgent(a.agentId)}
                >
                  <CircleDot size={16} />
                  <span>
                    {a.title}
                    <small>{agentMap.get(a.agentId)?.name}</small>
                  </span>
                  Review <ArrowRight size={16} />
                </button>
              ))}
            </section>
          )}
          {active.length > 0 && (
            <section>
              <h2>In progress</h2>
              {active.map((r) => (
                <button className="queue-item" key={r.id} onClick={onRuns}>
                  <Clock size={16} />
                  <span>
                    {r.title}
                    <small>
                      {agentMap.get(r.agentId)?.name} ·{" "}
                      {r.status.replaceAll("_", " ")}
                    </small>
                  </span>
                  Runs <ArrowRight size={16} />
                </button>
              ))}
            </section>
          )}
          {!active.length &&
            !pending.length &&
            !tasks.length &&
            !scheduled.length && (
              <section className="resting">
                <BudAvatar
                  avatarEmoji="bud:Lumi"
                  avatarColor="#a797ff"
                  size={78}
                />
                <h2>No tasks yet</h2>
                <p>Set up a routine to have your Bud check in on a schedule.</p>
                <button onClick={onSchedule}>
                  Open routines <ArrowRight size={16} />
                </button>
              </section>
            )}
          {BUCKETS.map((bucket) => {
            const items = tasks.filter((t) => t.bucket === bucket.key);
            if (!items.length) return null;
            return (
              <section key={bucket.key}>
                <div className="mb-2.5 flex items-center gap-2">
                  <h2 className="text-xs font-semibold uppercase tracking-wider text-neutral-500">
                    {bucket.label}
                  </h2>
                  <span className="rounded-full bg-black/[0.06] px-2 py-0.5 text-[11px] font-medium text-neutral-600">
                    {items.length}
                  </span>
                </div>

                {
                  <div className="space-y-2">
                    {items.map((task) => {
                      const agent = agentMap.get(task.agentId);
                      return (
                        <div
                          key={task.id}
                          className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-black/[0.06] bg-surface px-4 py-3.5 shadow-2xs transition hover:border-black/[0.14]"
                        >
                          <div className="flex items-center gap-3 min-w-0">
                            {bucket.key === "resolved" ? (
                              <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-600" />
                            ) : bucket.key === "working" ? (
                              <Clock className="h-4 w-4 shrink-0 text-blue-600" />
                            ) : (
                              <CircleDot className="h-4 w-4 shrink-0 text-amber-600" />
                            )}
                            <div className="min-w-0">
                              <div className="flex items-center gap-2">
                                <p className="truncate text-sm font-medium text-ink">
                                  {task.title}
                                </p>
                                {agent && (
                                  <span className="inline-flex items-center gap-1 rounded-full bg-neutral-100 px-2 py-0.5 text-[11px] text-neutral-600">
                                    <BudAvatar {...agent} size={20} />
                                    <span>{agent.name}</span>
                                  </span>
                                )}
                              </div>
                              <p className="mt-0.5 truncate text-xs text-neutral-500">
                                {task.subtitle}
                              </p>
                            </div>
                          </div>

                          <div className="flex items-center gap-2 shrink-0">
                            {bucket.key !== "resolved" && (
                              <button
                                onClick={() => void onResolveTask(task.id)}
                                className="rounded-xl border border-black/[0.08] px-3 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-50"
                              >
                                Resolve
                              </button>
                            )}
                            <button
                              onClick={() => onOpenAgent(task.agentId)}
                              className="inline-flex items-center gap-1 rounded-xl bg-action px-3 py-1.5 text-xs font-medium text-white hover:bg-neutral-800"
                            >
                              Open <ArrowRight className="h-3 w-3" />
                            </button>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                }
              </section>
            );
          })}
          {scheduled.length > 0 && (
            <section>
              <h2>{paused ? "Routines paused" : "Up next"}</h2>
              {scheduled.map((r) => (
                <button
                  className="queue-item"
                  key={r.id}
                  onClick={() => onOpenAgent(r.agentId)}
                >
                  <Clock size={16} />
                  <span>
                    {r.title}
                    <small>
                      {agentMap.get(r.agentId)?.name} · {r.scheduleLabel}
                    </small>
                  </span>
                  <time dateTime={r.nextRunAt}>
                    {new Date(r.nextRunAt).toLocaleString()}
                  </time>
                  <ArrowRight size={16} />
                </button>
              ))}
            </section>
          )}
        </div>
      </div>
    </div>
  );
}
