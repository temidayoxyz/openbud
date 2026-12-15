import { useState } from "react";
import { FileText, Plug, Save, ShieldCheck, Sparkles } from "lucide-react";
import type { AuditLog, Connector, MemoryFile } from "../types";

export function MemoryView({
  files,
  onSaveFile,
  onTriggerDream,
}: {
  files: MemoryFile[];
  onSaveFile: (name: string, content: string) => Promise<void>;
  onTriggerDream: () => Promise<void>;
}) {
  const [selected, setSelected] = useState<string>(files[0]?.name ?? "profile.md");
  const activeFile = files.find((f) => f.name === selected) ?? files[0];
  const [draft, setDraft] = useState<string>(activeFile?.content ?? "");
  const [saving, setSaving] = useState(false);

  const selectFile = (f: MemoryFile) => {
    setSelected(f.name);
    setDraft(f.content);
  };

  const handleSave = async () => {
    if (!activeFile) return;
    setSaving(true);
    try {
      await onSaveFile(activeFile.name, draft);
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
              File-backed memory shared across companions. Edit directly or run a dreaming pass.
            </p>
          </div>
          <button
            onClick={() => void onTriggerDream()}
            className="inline-flex items-center gap-2 rounded-xl bg-[#171717] px-4 py-2 text-xs font-medium text-white hover:bg-neutral-800"
          >
            <Sparkles className="h-3.5 w-3.5 text-[#A78BFA]" />
            Run Dreaming Pass
          </button>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
          <div className="space-y-1.5">
            {files.map((f) => (
              <button
                key={f.name}
                onClick={() => selectFile(f)}
                className={`flex w-full items-center gap-2.5 rounded-xl px-3 py-2.5 text-left text-xs font-medium transition ${
                  activeFile?.name === f.name
                    ? "bg-white text-[#171717] shadow-xs border border-black/[0.08]"
                    : "text-neutral-600 hover:bg-black/[0.04]"
                }`}
              >
                <FileText className="h-3.5 w-3.5 text-[#7C5CFF]" />
                <span>{f.name}</span>
              </button>
            ))}
          </div>

          <div className="md:col-span-3 rounded-2xl border border-black/[0.08] bg-white p-4 shadow-xs">
            <div className="mb-3 flex items-center justify-between">
              <span className="font-mono text-xs font-semibold text-neutral-700">
                memory/{activeFile?.name}
              </span>
              <button
                onClick={() => void handleSave()}
                disabled={saving}
                className="inline-flex items-center gap-1.5 rounded-lg bg-[#171717] px-3 py-1.5 text-xs font-medium text-white hover:bg-neutral-800 disabled:opacity-50"
              >
                <Save className="h-3.5 w-3.5" />
                {saving ? "Saving..." : "Save"}
              </button>
            </div>
            <textarea
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              rows={16}
              className="w-full rounded-xl border border-black/[0.08] bg-[#FAF9F7] p-3.5 font-mono text-xs leading-relaxed text-neutral-800 focus:outline-none focus:border-black/25"
            />
          </div>
        </div>
      </div>
    </div>
  );
}

export function ConnectorsView({
  connectors,
  onToggle,
}: {
  connectors: Connector[];
  onToggle: (id: string, enabled: boolean) => Promise<void>;
}) {
  return (
    <div className="flex-1 overflow-y-auto bg-[#FAF9F7] px-8 py-8">
      <div className="mx-auto max-w-3xl">
        <div className="mb-6">
          <h1 className="text-xl font-semibold text-[#171717]">Connectors</h1>
          <p className="mt-1 text-sm text-neutral-500">
            Local tools and MCP integrations available to your companions.
          </p>
        </div>

        <div className="space-y-2.5">
          {connectors.map((c) => (
            <div
              key={c.id}
              className="flex items-center justify-between gap-4 rounded-2xl border border-black/[0.06] bg-white px-5 py-4"
            >
              <div className="flex items-start gap-3 min-w-0">
                <div className="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-[#FAF9F7] border border-black/[0.06]">
                  <Plug className="h-4 w-4 text-[#7C5CFF]" />
                </div>
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <p className="text-sm font-medium text-[#171717]">{c.name}</p>
                    <span className="rounded-full bg-neutral-100 px-2 py-0.5 text-[11px] text-neutral-500">
                      {c.category}
                    </span>
                  </div>
                  <p className="mt-0.5 text-xs text-neutral-500">{c.description}</p>
                </div>
              </div>

              <button
                onClick={() => void onToggle(c.id, !c.connected)}
                className={`shrink-0 rounded-xl px-3.5 py-1.5 text-xs font-medium transition ${
                  c.connected
                    ? "border border-emerald-200 bg-emerald-50 text-emerald-700 hover:bg-emerald-100"
                    : "border border-black/[0.1] bg-white text-neutral-700 hover:bg-neutral-50"
                }`}
              >
                {c.connected ? "Connected" : "Connect"}
              </button>
            </div>
          ))}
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
          <h1 className="text-xl font-semibold text-[#171717]">Audit &amp; Traces</h1>
          <p className="mt-1 text-sm text-neutral-500">
            Every routine run, approval decision, dreaming pass, and kill-switch action is logged locally.
          </p>
        </div>

        <div className="space-y-2">
          {logs.map((log) => (
            <div
              key={log.id}
              className="flex items-start justify-between gap-4 rounded-2xl border border-black/[0.06] bg-white px-4 py-3"
            >
              <div className="flex items-start gap-2.5 min-w-0">
                <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-[#7C5CFF]" />
                <div className="min-w-0">
                  <p className="text-xs font-medium text-neutral-900">{log.summary}</p>
                  {log.details && (
                    <p className="mt-0.5 text-[11px] text-neutral-500">{log.details}</p>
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
          ))}
        </div>
      </div>
    </div>
  );
}
