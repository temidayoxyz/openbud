import { RuntimeInstall } from "./BudControls";
import { AvatarPicker, defaultAvatar, defaultColor } from "./BudAvatar";
import { useEffect, useState } from "react";
import {
  ArrowRight,
  CalendarClock,
  FolderOpen,
  NotebookPen,
  Sprout,
} from "lucide-react";
import { api } from "../api";
import type { Agent, RuntimeStatus } from "../types";

interface SetupProps {
  runtime: RuntimeStatus | null;
  first: boolean;
  existing?: Agent;
  onRefresh: () => Promise<void>;
  onCreated: (agent: Agent, task: string) => void;
  onCancel: () => void;
}

const principles = [
  [
    FolderOpen,
    "Choose a workspace",
    "OpenCode runs tools in the folder you choose. Its permission settings control which actions need approval. The folder is not a sandbox.",
  ],
  [
    NotebookPen,
    "Decide what to share",
    "OpenBud saves chats and memory locally. Messages and relevant context go to your chosen model provider. You can review and edit memory at any time.",
  ],
  [
    CalendarClock,
    "Set your own schedule",
    "No routines are enabled. When you add one, it can run with this tab closed while the server is on.",
  ],
] as const;

export function Setup({
  first,
  runtime,
  existing,
  onRefresh,
  onCreated,
  onCancel,
}: SetupProps) {
  const [stage, setStage] = useState<"welcome" | "connect" | "profile">(
    first ? "welcome" : "profile",
  );
  const [avatar, setAvatar] = useState({
    avatarEmoji: existing?.avatarEmoji ?? defaultAvatar,
    avatarColor: existing?.avatarColor ?? defaultColor,
  });
  const [model, setModel] = useState(existing?.model ?? "");
  const [refresh, setRefresh] = useState(0);
  const [hasTask, setHasTask] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [models, setModels] = useState<string[] | null>(null);
  const discovering = stage !== "welcome" && runtime?.opencodeConnected;
  useEffect(() => {
    if (!discovering) return;
    let stale = false;
    void api
      .models()
      .then((list) => {
        if (!stale) setModels(list);
      })
      .catch(() => {
        if (!stale) setModels([]);
      });
    return () => {
      stale = true;
    };
  }, [discovering, refresh]);

  async function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    const data = new FormData(event.currentTarget);
    const read = (name: string) => String(data.get(name) ?? "").trim();
    if (!read("name") || !read("role")) {
      setError("Enter a name and a role.");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const profile = {
        name: read("name"),
        role: read("role"),
        ...avatar,
        systemPrompt: read("instructions") || undefined,
        workspacePath: read("workspace") || undefined,
        model: model.trim() || undefined,
      };
      const saved = existing
        ? await api.editAgent(existing.id, profile)
        : await api.createAgent(profile);
      onCreated(saved, read("task"));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setBusy(false);
    }
  }

  return (
    <main className="flex min-h-dvh flex-col bg-surface px-6 py-8 text-ink">
      <div className="m-auto w-full max-w-lg">
        <div className="mb-9 flex items-center gap-2 text-base font-semibold tracking-tight">
          <span className="rounded-xl bg-brand p-2 text-white">
            <Sprout size={22} />
          </span>
          OpenBud
        </div>
        {stage === "welcome" ? (
          <>
            <h1 className="text-3xl font-semibold tracking-tight">
              Welcome to OpenBud
            </h1>
            <p className="mt-3 text-[15px] leading-6 text-neutral-500">
              Your workspace is empty. You’ll create your first Bud and decide
              how it works with you.
            </p>
            <ul className="my-8 space-y-6">
              {principles.map(([Icon, title, body]) => (
                <li key={title} className="flex gap-4">
                  <Icon size={20} className="mt-0.5 shrink-0 text-brand" />
                  <div>
                    <h2 className="text-sm font-semibold">{title}</h2>
                    <p className="mt-1 text-sm leading-6 text-neutral-500">
                      {body}
                    </p>
                  </div>
                </li>
              ))}
            </ul>
            <button className="primary" onClick={() => setStage("connect")}>
              Continue <ArrowRight size={17} />
            </button>
          </>
        ) : stage === "connect" ? (
          <>
            <h1 className="text-2xl font-semibold tracking-tight">
              Connect OpenCode
            </h1>
            <p className="mt-2 text-sm leading-6 text-neutral-500">
              OpenCode connects your Bud to a model and runs tools on this
              computer. You choose which provider receives your requests.
            </p>
            <div className="setup my-6 space-y-4 rounded-xl border border-black/10 p-5">
              <p role="status" className="text-sm font-semibold">
                {runtime?.opencodeConnected
                  ? `OpenCode ${runtime.opencodeVersion ?? ""} connected`
                  : "OpenCode is offline"}
              </p>
              <RuntimeInstall
                refresh={onRefresh}
                connected={runtime?.opencodeConnected}
              />
              {runtime?.opencodeConnected && (
                <label>
                  Model
                  <select
                    value={model}
                    onChange={(e) => setModel(e.target.value)}
                  >
                    <option value="">Use server default</option>
                    {models?.map((id) => (
                      <option key={id}>{id}</option>
                    ))}
                  </select>
                </label>
              )}
              <p className="text-sm leading-6 text-neutral-500">
                {!runtime?.opencodeConnected
                  ? "Install the CLI, then check again. If it’s installed outside your PATH, restart OpenBud with OPENCODE_BIN set to its location."
                  : !models
                    ? "Checking available models…"
                    : models.length
                      ? `${models.length} models listed. Some require a provider login.`
                      : "No models found. Run opencode auth login in your terminal and check again."}
              </p>
              <div className="flex flex-wrap gap-5 text-sm font-medium text-brand">
                <a
                  href="https://opencode.ai/docs/"
                  target="_blank"
                  rel="noreferrer"
                >
                  Installation guide ↗
                </a>
                <button
                  type="button"
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      await onRefresh();
                      setModels(null);
                      setRefresh((n) => n + 1);
                    } finally {
                      setBusy(false);
                    }
                  }}
                >
                  {busy ? "Checking…" : "Check again"}
                </button>
              </div>
            </div>
            <div className="flex items-center justify-between">
              <button
                className="text-sm text-neutral-500"
                onClick={() => setStage("welcome")}
              >
                Back
              </button>
              <button className="primary" onClick={() => setStage("profile")}>
                {runtime?.opencodeConnected
                  ? "Set up my Bud"
                  : "Continue offline"}{" "}
                <ArrowRight size={17} />
              </button>
            </div>
          </>
        ) : (
          <>
            <h1 className="text-2xl font-semibold tracking-tight">
              {existing
                ? "Edit your Bud"
                : first
                  ? "Create your first Bud"
                  : "Create a Bud"}
            </h1>
            <p className="mt-2 text-sm text-neutral-500">
              {existing
                ? "Changing the name, role, instructions, folder or model starts a fresh model session. Your messages and memory stay here."
                : "Choose a look and tell your Bud how to help."}
            </p>
            <form className="setup mt-6 space-y-4" onSubmit={submit}>
              <AvatarPicker value={avatar} onChange={setAvatar} />
              <label>
                Name
                <input
                  name="name"
                  defaultValue={existing?.name}
                  required
                  maxLength={80}
                />
              </label>
              <label>
                Role or goal
                <input
                  name="role"
                  defaultValue={existing?.role}
                  required
                  placeholder="What should this Bud help you with?"
                />
              </label>
              <label>
                Instructions <span>· optional</span>
                <textarea
                  name="instructions"
                  defaultValue={existing?.systemPrompt}
                  rows={2}
                  placeholder="How should it work, communicate, and ask for approval?"
                />
              </label>
              <details className="space-y-3">
                <summary className="cursor-pointer text-sm font-medium">
                  Workspace and model
                </summary>
                <label>
                  Workspace folder
                  <input
                    name="workspace"
                    defaultValue={existing?.workspacePath}
                    placeholder={runtime?.workspaceDir ?? "Server workspace"}
                  />
                </label>
                <label>
                  Model
                  <input
                    name="model"
                    value={model}
                    onChange={(e) => setModel(e.target.value)}
                    list="models"
                    placeholder="Server default or provider/model"
                  />
                </label>
                <datalist id="models">
                  {models?.map((id) => (
                    <option key={id} value={id} />
                  ))}
                </datalist>
                <p className="text-xs leading-5 text-neutral-500" role="status">
                  {!runtime?.opencodeConnected
                    ? "OpenCode is offline. You can create your Bud now and connect before chatting."
                    : models === null
                      ? "Checking OpenCode models…"
                      : models.length
                        ? "Choose a model from OpenCode or leave blank to use the configured default."
                        : "No models found. Configure a provider in OpenCode before chatting."}
                </p>
              </details>
              {!existing && (
                <label>
                  First task <span>· optional</span>
                  <textarea
                    name="task"
                    rows={2}
                    placeholder="Leave blank to start with an empty conversation."
                    onChange={(e) => setHasTask(!!e.target.value.trim())}
                  />
                </label>
              )}
              {error && (
                <p role="alert" className="text-sm text-rose-700">
                  {error}
                </p>
              )}
              <div className="flex items-center justify-between pt-2">
                <button
                  type="button"
                  disabled={busy}
                  className="text-sm text-neutral-600"
                  onClick={() => (first ? setStage("connect") : onCancel())}
                >
                  {first ? "Back" : "Cancel"}
                </button>
                <button type="submit" disabled={busy} className="primary">
                  {busy
                    ? "Saving…"
                    : existing
                      ? "Save changes"
                      : hasTask
                        ? "Create Bud and start task"
                        : "Create Bud"}{" "}
                  <ArrowRight size={16} />
                </button>
              </div>
            </form>
          </>
        )}
      </div>
    </main>
  );
}
