import { useEffect, useMemo, useState } from "react";
import { FileText, Save, ShieldAlert, ShieldCheck, Sparkles } from "lucide-react";
import type { AuditLog, MemoryFile, RuntimeStatus } from "../types";

type Scope = "agent" | "user";

export function MemoryView({
  userFiles,
  agentFiles,
  agentName,
  agentId,
  onSaveFile,
  onTriggerDream,
}: {
  userFiles: MemoryFile[];
  agentFiles: MemoryFile[];
  agentName: string;
  agentId: string;
  onSaveFile: (
    name: string,
    scope: Scope,
    agentId: string | undefined,
    content: string
  ) => Promise<void>;
  onTriggerDream: (agentId: string) => Promise<void>;
}) {
  const [scope, setScope] = useState<Scope>("agent");
  const [selected, setSelected] = useState<string>("profile.md");
  const files = scope === "agent" ? agentFiles : userFiles;
  const activeFile = useMemo(
    () => files.find((f) => f.name === selected) ?? files[0],
    [files, selected]
  );
  const [draft, setDraft] = useState<string>("");
  const [saving, setSaving] = useState(false);
  const dirty = draft !== (activeFile?.content ?? "");

  // Resync the draft when the underlying file changes externally (e.g. a
  // dreaming pass) — but never clobber unsaved typing.
  useEffect(() => {
    if (!dirty) setDraft(activeFile?.content ?? "");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeFile?.name, activeFile?.scope, activeFile?.updatedAt]);

  const handleSave = async () => {
    if (!activeFile) return;
    setSaving(true);
    try {
      await onSaveFile(
        activeFile.name,
        scope,
        scope === "agent" ? agentId : undefined,
        draft
      );
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="flex-1 overflow-y-auto bg-[#FAF9F7] px-8 py-8">
      <div className="mx-auto max-w-4xl">
        <div className="mb-6 flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="text-xl font-semibold text-[#171717]">Persistent Memory</h1>
            <p className="mt-1 text-sm text-neutral-500">
              {agentName}&rsquo;s scoped memory plus shared user knowledge. Prompts receive a
              ranked, bounded selection — edits here take effect on the next turn.
            </p>
          </div>
          {scope === "agent" && (
            <button
              onClick={() => void onTriggerDream(agentId)}
              className="inline-flex items-center gap-2 rounded-xl bg-[#171717] px-4 py-2 text-xs font-medium text-white hover:bg-neutral-800"
            >
              <Sparkles className="h-3.5 w-3.5 text-[#A78BFA]" />
              Run Dreaming Pass
            </button>
          )}
        </div>

        <div className="mb-4 inline-flex rounded-xl border border-black/[0.08] bg-white p-1" role="tablist" aria-label="Memory scope">
          {(
            [
              ["agent", `${agentName} (scoped)`],
              ["user", "Shared (all companions)"],
            ] as [Scope, string][]
          ).map(([value, label]) => (
            <button
              key={value}
              role="tab"
              aria-selected={scope === value}
              onClick={() => {
                setScope(value);
                setSelected("profile.md");
                setDraft("");
              }}
              className={`rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                scope === value
                  ? "bg-[#171717] text-white"
                  : "text-neutral-600 hover:bg-black/[0.04]"
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="grid grid-cols-1 gap-4 md:grid-cols-4">
          <div className="space-y-1.5">
            {files.map((f) => (
              <button
                key={`${f.scope}:${f.name}`}
                onClick={() => {
                  setSelected(f.name);
                  setDraft(f.content);
                }}
                className={`flex w-full items-center gap-2.5 rounded-xl px-3 py-2.5 text-left text-xs font-medium transition ${
                  activeFile?.name === f.name
                    ? "border border-black/[0.08] bg-white shadow-xs text-[#171717]"
                    : "text-neutral-600 hover:bg-black/[0.04]"
                }`}
                aria-pressed={activeFile?.name === f.name}
              >
                <FileText className="h-3.5 w-3.5 text-[#7C5CFF]" />
                <span>{f.name}</span>
              </button>
            ))}
            <p className="px-1 pt-1 text-[11px] leading-relaxed text-neutral-400">
              Agent-scoped files are only ever injected into {agentName}&rsquo;s prompts.
              Shared files go to every companion.
            </p>
          </div>

          <div className="rounded-2xl border border-black/[0.08] bg-white p-4 shadow-xs md:col-span-3">
            <div className="mb-3 flex items-center justify-between">
              <span className="font-mono text-xs font-semibold text-neutral-700">
                {scope === "agent" ? `memory/agents/${agentId}` : "memory"}/{activeFile?.name}
              </span>
              <button
                onClick={() => void handleSave()}
                disabled={saving || !dirty}
                className="inline-flex items-center gap-1.5 rounded-lg bg-[#171717] px-3 py-1.5 text-xs font-medium text-white hover:bg-neutral-800 disabled:opacity-40"
              >
                <Save className="h-3.5 w-3.5" />
                {saving ? "Saving..." : dirty ? "Save changes" : "Saved"}
              </button>
            </div>
            <textarea
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              rows={16}
              aria-label={`Edit ${activeFile?.name ?? "memory file"}`}
              className="w-full rounded-xl border border-black/[0.08] bg-[#FAF9F7] p-3.5 font-mono text-xs leading-relaxed text-neutral-800 focus:border-black/25 focus:outline-none"
            />
            {activeFile && (
              <p className="mt-2 text-[11px] text-neutral-400">
                Last updated {new Date(activeFile.updatedAt).toLocaleString()}
                {dirty ? " · unsaved changes" : ""}
              </p>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

export function AuditView({ logs }: { logs: AuditLog[] }) {
  return (
    <div className="flex-1 overflow-y-auto bg-[#FAF9F7] px-8 py-8">
      <div className="mx-auto max-w-3xl">
        <div className="mb-6">
          <h1 className="text-xl font-semibold text-[#171717]">Audit Trail</h1>
          <p className="mt-1 text-sm text-neutral-500">
            Safety-relevant events: turns, failures, approvals, kill-switch changes, memory
            consolidation, and recovery.
          </p>
        </div>
        {logs.length === 0 ? (
          <div className="rounded-2xl border border-dashed border-black/10 bg-white/60 p-8 text-center text-sm text-neutral-500">
            No audit events yet.
          </div>
        ) : (
          <div className="space-y-2">
            {logs.map((log) => {
              const failed = /failed|expired|interrupted/.test(log.eventType);
              return (
                <div
                  key={log.id}
                  className="flex items-center justify-between gap-4 rounded-2xl border border-black/[0.06] bg-white px-4 py-3 shadow-2xs"
                >
                  <div className="flex min-w-0 items-start gap-2.5">
                    {failed ? (
                      <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0 text-rose-500" />
                    ) : (
                      <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-[#7C5CFF]" />
                    )}
                    <div className="min-w-0">
                      <p className="text-xs font-medium text-neutral-900">{log.summary}</p>
                      <p className="mt-0.5 font-mono text-[10px] uppercase tracking-wide text-neutral-400">
                        {log.eventType}
                      </p>
                      {log.details && (
                        <p className="mt-0.5 truncate text-[11px] text-neutral-500">{log.details}</p>
                      )}
                    </div>
                  </div>
                  <span className="shrink-0 font-mono text-[11px] text-neutral-400">
                    {new Date(log.createdAt).toLocaleTimeString([], {
                      hour: "2-digit",
                      minute: "2-digit",
                    })}
                  </span>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}

export function SettingsView({
  runtime,
  onToggleKillSwitch,
  onRefreshRuntime,
}: {
  runtime: RuntimeStatus | null;
  onToggleKillSwitch: () => Promise<void>;
  onRefreshRuntime: () => Promise<void>;
}) {
  const rows: [string, string][] = [
    ["OpenCode endpoint", runtime?.opencodeUrl ?? "—"],
    ["OpenCode version", runtime?.opencodeVersion ?? "unknown"],
    [
      "Connection",
      runtime?.opencodeConnected ? "Live" : "Unreachable",
    ],
    ["Last error", runtime?.lastError ?? "none"],
    ["Workspace directory", runtime?.workspaceDir ?? "—"],
    ["Data directory", runtime?.dataDir ?? "—"],
  ];
  return (
    <div className="flex-1 overflow-y-auto bg-[#FAF9F7] px-8 py-8">
      <div className="mx-auto max-w-3xl">
        <div className="mb-6">
          <h1 className="text-xl font-semibold text-[#171717]">Settings & Diagnostics</h1>
          <p className="mt-1 text-sm text-neutral-500">
            Local runtime state. The API token for this launch lives at{" "}
            <span className="font-mono text-xs">api-token.txt</span> inside the data directory;
            the embedded UI fetches it same-origin automatically.
          </p>
        </div>

        <div className="rounded-2xl border border-black/[0.06] bg-white shadow-2xs">
          <dl className="divide-y divide-black/[0.05]">
            {rows.map(([label, value]) => (
              <div key={label} className="flex items-center justify-between gap-6 px-5 py-3.5">
                <dt className="text-xs font-medium text-neutral-500">{label}</dt>
                <dd className="truncate font-mono text-xs text-neutral-800" title={value}>
                  {value}
                </dd>
              </div>
            ))}
          </dl>
        </div>

        <div className="mt-4 flex flex-wrap items-center gap-2">
          <button
            onClick={() => void onToggleKillSwitch()}
            className={`inline-flex items-center gap-2 rounded-xl px-4 py-2 text-xs font-medium transition ${
              runtime?.killSwitchPaused
                ? "bg-rose-100 text-rose-800 hover:bg-rose-200"
                : "bg-[#171717] text-white hover:bg-neutral-800"
            }`}
            aria-label={runtime?.killSwitchPaused ? "Resume background routines" : "Pause background routines (kill switch)"}
          >
            <ShieldAlert className="h-3.5 w-3.5" />
            {runtime?.killSwitchPaused
              ? "Kill switch ON — resume routines"
              : "Kill switch OFF — pause all routines"}
          </button>
          <button
            onClick={() => void onRefreshRuntime()}
            className="inline-flex items-center gap-2 rounded-xl border border-black/[0.1] bg-white px-4 py-2 text-xs font-medium text-neutral-700 hover:bg-neutral-50"
          >
            Re-probe OpenCode now
          </button>
        </div>
        <p className="mt-3 max-w-xl text-[11px] leading-relaxed text-neutral-400">
          The kill switch blocks new autonomous (scheduled/triggered) runs. Conversations you
          start manually keep working; already-running work finishes its current turn.
        </p>
      </div>
    </div>
  );
}
