import { RuntimeInstall } from "./BudControls";
import { ModelPicker } from "./ModelPicker";
import {
  BudAvatar,
  AvatarPicker,
  defaultAvatar,
  defaultColor,
} from "./BudAvatar";
import { useEffect, useState } from "react";
import {
  ArrowRight,
  CalendarClock,
  FolderOpen,
  NotebookPen,
  Moon,
  Sun,
  Check,
} from "lucide-react";
import { api } from "../api";
import type { Agent, RuntimeStatus } from "../types";

interface SetupProps {
  dark?: boolean;
  toggleTheme?: () => void;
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
    "Choose where your Bud works and which tools need approval.",
  ],
  [
    NotebookPen,
    "Decide what to share",
    "Chats are saved locally. Your provider receives messages and relevant context.",
  ],
  [
    CalendarClock,
    "Set your own schedule",
    "Routines continue with the tab closed while OpenBud runs.",
  ],
] as const;

export function Setup({
  first,
  dark,
  toggleTheme,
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
    <main className="launch" data-stage={stage}>
      <aside className="observatory">
        <div className="wordmark">
          <img src="/openbud.webp" width={32} alt="" />
          OpenBud
        </div>
        <div className="constellation" aria-hidden>
          <div className="orbit" />
          <div className="orbit outer" />
          <div className="satellite one">
            <BudAvatar
              avatarEmoji={
                stage === "profile" && avatar.avatarEmoji === "bud:Nova"
                  ? "bud:Sol"
                  : "bud:Nova"
              }
              avatarColor="#ffce58"
              size={82}
            />
          </div>
          <div className="satellite two">
            <BudAvatar
              avatarEmoji={
                stage === "profile" && avatar.avatarEmoji === "bud:Pip"
                  ? "bud:Lumi"
                  : "bud:Pip"
              }
              avatarColor="#a797ff"
              size={85}
            />
          </div>
          <div className="hero-bud">
            {stage === "profile" ? (
              <BudAvatar {...avatar} size={256} />
            ) : (
              <img
                src="/openbud.webp"
                alt=""
                style={{ transform: "rotate(7deg)" }}
              />
            )}
          </div>
          <i className="shine s1" />
          <i className="shine s2" />
          <i className="shine s3" />
        </div>
        {first && (
          <ol aria-label="Setup progress" className="stages">
            {["Welcome", "Connect", "Create"].map((title, i) => {
              const here = ["welcome", "connect", "profile"].indexOf(stage);
              return (
                <li key={title} aria-current={i === here ? "step" : undefined}>
                  <span>{i < here ? <Check size={14} /> : i + 1}</span>
                  {title}
                </li>
              );
            })}
          </ol>
        )}
      </aside>
      <section className="launch-body">
        {toggleTheme && (
          <button
            className="theme-orb"
            aria-label={dark ? "Use light mode" : "Use dark mode"}
            onClick={toggleTheme}
          >
            {dark ? <Sun size={18} /> : <Moon size={18} />}
          </button>
        )}
        <div className="launch-inner">
          {stage === "welcome" ? (
            <>
              <h1 className="text-3xl font-semibold tracking-tight">
                Welcome to <span>OpenBud</span>
              </h1>
              <p className="mt-3 text-[15px] leading-6 text-neutral-500">
                Create an assistant that remembers your preferences.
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
                Choose the model your Bud will use.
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
                  <ModelPicker
                    models={models}
                    value={model}
                    onPick={setModel}
                  />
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
                  {!runtime?.opencodeConnected && (
                    <a
                      href="https://opencode.ai/docs/"
                      target="_blank"
                      rel="noreferrer"
                    >
                      Installation guide
                    </a>
                  )}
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
                <div className="flex items-center justify-between gap-3 text-sm">
                  Model{" "}
                  <ModelPicker
                    models={discovering ? models : []}
                    value={model}
                    onPick={setModel}
                  />
                </div>
                <label>
                  Name
                  <input
                    name="name"
                    placeholder="Give your Bud a name"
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
                  <p
                    className="text-xs leading-5 text-neutral-500"
                    role="status"
                  >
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
      </section>
    </main>
  );
}
