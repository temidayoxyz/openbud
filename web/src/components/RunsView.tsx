import { ReviewRun } from "./BudControls";
import { useEffect, useRef, useState } from "react";
import { ChevronDown, ChevronRight, Square } from "lucide-react";
import { api } from "../api";
import type { Agent, Run, RunEvent } from "../types";

const ACTIVE = new Set(["queued", "running", "waiting_approval"]);

const STATUS_STYLES: Record<string, string> = {
  queued: "bg-neutral-100 text-neutral-600",
  running: "bg-blue-50 text-blue-700",
  waiting_approval: "bg-amber-50 text-amber-700",
  succeeded: "bg-emerald-50 text-emerald-700",
  failed: "bg-rose-50 text-rose-700",
  interrupted: "bg-orange-50 text-orange-700",
  cancelled: "bg-neutral-100 text-neutral-500",
};

function formatTime(iso: string | null): string {
  if (!iso) return "—";
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString();
}

function eventSummary(ev: RunEvent): string {
  const p = ev.payload as Record<string, unknown>;
  if (ev.kind === "text") return String(p.delta ?? "");
  if (ev.kind === "reasoning") return `reasoning: ${String(p.delta ?? "")}`;
  if (ev.kind.startsWith("session.tool.")) {
    const content = Array.isArray(p.content)
      ? p.content
          .map((part) => part.text)
          .filter(Boolean)
          .join("\n")
      : "";
    const status = ev.kind.split(".").pop();
    const details =
      content ||
      (p.error as { message?: string })?.message ||
      p.preview ||
      (p.input ? JSON.stringify(p.input) : "");
    return [String(p.tool ?? "Tool") + " · " + status, details]
      .filter(Boolean)
      .join("\n");
  }
  if (ev.kind === "question") return "Question · " + String(p.phase);
  if (ev.kind === "permission") return `permission · ${String(p.phase ?? "")}`;
  if (ev.kind === "status") return `status · ${String(p.phase ?? "")}`;
  return `${ev.kind} · ${JSON.stringify(p).slice(0, 180)}`;
}

export function RunsView({
  runs,
  liveEvents,
  agents,
  onCancelRun,
  onOpenAgent,
}: {
  runs: Run[];
  liveEvents: Record<string, RunEvent[]>;
  agents: Agent[];
  onCancelRun: (runId: string) => Promise<void>;
  onOpenAgent: (agentId: string) => void;
}) {
  const [expanded, setExpanded] = useState<
    Record<string, RunEvent[] | "loading" | "error">
  >({});
  const agentMap = new Map(agents.map((a) => [a.id, a]));

  // Refresh an expanded trail once when the live stream ends. Other
  // updates arrive on the single app-wide SSE subscription.
  const activeIds = runs
    .filter((r) => ACTIVE.has(r.status))
    .map((r) => r.id)
    .join(",");
  const previousActive = useRef(activeIds);
  useEffect(() => {
    const current = new Set(activeIds.split(","));
    for (const id of previousActive.current.split(",")) {
      if (!id || current.has(id) || !expanded[id]) continue;
      void api
        .listRunEvents(id)
        .then((events) =>
          setExpanded((prev) => (prev[id] ? { ...prev, [id]: events } : prev)),
        )
        .catch(() =>
          setExpanded((prev) => (prev[id] ? { ...prev, [id]: "error" } : prev)),
        );
    }
    previousActive.current = activeIds;
  }, [activeIds, expanded]);

  const toggle = async (runId: string) => {
    if (expanded[runId]) {
      setExpanded((prev) => {
        const next = { ...prev };
        delete next[runId];
        return next;
      });
      return;
    }
    setExpanded((prev) => ({ ...prev, [runId]: "loading" }));
    try {
      const events = await api.listRunEvents(runId);
      setExpanded((prev) => ({ ...prev, [runId]: events }));
    } catch {
      setExpanded((prev) => ({ ...prev, [runId]: "error" }));
    }
  };

  return (
    <div className="workspace-page flex-1 overflow-y-auto px-4 py-5 sm:px-8 sm:py-8">
      <div className="mx-auto max-w-3xl">
        <div className="mb-6">
          <h1 className="text-xl font-semibold text-ink">Runs</h1>
        </div>

        {runs.length === 0 ? (
          <div className="rounded-xl border border-dashed border-black/10 bg-surface/60 p-8 text-center text-sm text-neutral-500">
            No runs yet.
          </div>
        ) : (
          <div className="space-y-2">
            {runs.map((run) => {
              const agent = agentMap.get(run.agentId);
              const snapshot = expanded[run.id];
              const events =
                Array.isArray(snapshot) && liveEvents[run.id]
                  ? [
                      ...new Map(
                        [...snapshot, ...liveEvents[run.id]].map((e) => [
                          e.seq,
                          e,
                        ]),
                      ).values(),
                    ].sort((a, b) => a.seq - b.seq)
                  : snapshot;
              const isActive = ACTIVE.has(run.status);
              return (
                <div
                  key={run.id}
                  className="rounded-xl border border-black/[0.06] bg-surface px-4 py-3.5 shadow-2xs"
                >
                  <div className="flex flex-wrap items-center gap-3">
                    <span
                      className={`shrink-0 rounded-full px-2 py-0.5 text-[11px] font-medium ${
                        STATUS_STYLES[run.status] ??
                        "bg-neutral-100 text-neutral-600"
                      }`}
                    >
                      {run.status === "waiting_approval"
                        ? "Needs input"
                        : run.status}
                    </span>
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-sm font-medium text-ink">
                        {run.title}
                      </p>
                      <p className="truncate text-xs text-neutral-500">
                        {run.kind}
                        {agent ? ` · ${agent.name}` : ""} · started{" "}
                        {formatTime(run.startedAt ?? run.createdAt)}
                        {run.finishedAt
                          ? ` · finished ${formatTime(run.finishedAt)}`
                          : ""}
                      </p>
                    </div>
                    {isActive && (
                      <button
                        onClick={() => void onCancelRun(run.id)}
                        className="inline-flex shrink-0 items-center gap-1 rounded-lg border border-rose-200 bg-rose-50 px-2 py-1 text-[11px] font-medium text-rose-700 hover:bg-rose-100"
                        aria-label={`Cancel run ${run.title}`}
                      >
                        <Square className="h-3 w-3" /> Stop
                      </button>
                    )}
                    <button
                      onClick={() => void toggle(run.id)}
                      className="inline-flex shrink-0 items-center gap-1 rounded-lg px-2 py-1 text-[11px] font-medium text-neutral-500 hover:bg-black/[0.04]"
                      aria-expanded={events !== undefined}
                      aria-label={
                        events ? "Hide run events" : "Show run events"
                      }
                    >
                      {events ? (
                        <ChevronDown className="h-3.5 w-3.5" />
                      ) : (
                        <ChevronRight className="h-3.5 w-3.5" />
                      )}
                      Events
                    </button>
                    {agent && (
                      <button
                        onClick={() => onOpenAgent(agent.id)}
                        className="shrink-0 rounded-lg px-2 py-1 text-[11px] font-medium text-neutral-500 hover:bg-black/[0.04]"
                      >
                        Open
                      </button>
                    )}
                  </div>
                  {run.status === "interrupted" && agent && (
                    <ReviewRun run={run} open={onOpenAgent} />
                  )}
                  {run.error && (
                    <p className="mt-2 text-xs text-rose-700" role="alert">
                      {run.error}
                    </p>
                  )}
                  {!run.error && run.resultPreview && (
                    <p className="mt-2 truncate text-xs italic text-neutral-500">
                      “{run.resultPreview}”
                    </p>
                  )}
                  {events === "error" && (
                    <p role="alert" className="text-sm text-rose-700">
                      Could not load events. Close and reopen to retry.
                    </p>
                  )}
                  {events === "loading" && (
                    <p className="mt-3 text-xs text-neutral-400" role="status">
                      Loading events…
                    </p>
                  )}
                  {Array.isArray(events) && (
                    <ol className="mt-3 space-y-1 border-t border-black/[0.05] pt-3">
                      {events.length === 0 && (
                        <li className="text-xs text-neutral-400">
                          No events recorded.
                        </li>
                      )}
                      {events.slice(-200).map((ev) => (
                        <li key={ev.id} className="flex gap-2 text-[11px]">
                          <span className="w-8 shrink-0 text-right font-mono text-neutral-300">
                            {ev.seq}
                          </span>
                          <span className="min-w-0 flex-1 whitespace-pre-wrap break-words font-mono text-neutral-600">
                            {eventSummary(ev)}
                          </span>
                        </li>
                      ))}
                      {events.length > 200 && (
                        <li className="text-[11px] text-neutral-400">
                          …and {events.length - 200} earlier events
                        </li>
                      )}
                    </ol>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
