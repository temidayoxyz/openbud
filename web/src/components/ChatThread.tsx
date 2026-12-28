import { ModelPicker } from "./ModelPicker";
import { BudAvatar } from "./BudAvatar";
import { useEffect, useRef, useState } from "react";
import {
  ArrowUp,
  Paperclip,
  CalendarClock,
  ListChecks,
  NotebookPen,
  Check,
  Clock,
  PanelRightClose,
  PanelRightOpen,
  ShieldAlert,
  Sparkles,
  Square,
  X,
} from "lucide-react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import type { Agent, Message, Run, RuntimeStatus } from "../types";

interface Props {
  onPickModel?: (model: string) => Promise<void>;
  agent: Agent;
  failedFirstTask?: string;
  onDraftReceived?: () => void;
  messages: Message[];
  runtime: RuntimeStatus | null;
  inspectorOpen: boolean;
  onToggleInspector: () => void;
  onSendMessage: (content: string) => Promise<void>;
  onResolveApproval: (approvalId: string, approved: boolean) => Promise<void>;
  onTriggerDream: () => Promise<void>;
  activeRun: Run | null;
  onOpenBackground?: () => void;
  streamingText: string;
  activityNotes: string[];
  onCancelRun: (runId: string) => Promise<void>;
}

export function Markdown({ children }: { children: string }) {
  return (
    <div className="md-body">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          a: ({ href, children }) => (
            <a href={href} target="_blank" rel="noreferrer">
              {children}
            </a>
          ),
        }}
      >
        {children}
      </ReactMarkdown>
    </div>
  );
}

export function ChatThread({
  agent,
  onPickModel,
  failedFirstTask,
  onDraftReceived,
  messages,
  runtime,
  inspectorOpen,
  onToggleInspector,
  onSendMessage,
  onResolveApproval,
  onTriggerDream,
  activeRun,
  onOpenBackground,
  streamingText,
  activityNotes,
  onCancelRun,
}: Props) {
  const draftKey = "openbud.draft." + agent.id;
  const [input, setInput] = useState(
    () => sessionStorage.getItem(draftKey) ?? "",
  );
  useEffect(() => {
    if (!failedFirstTask) return;
    setInput((prev) =>
      prev ? failedFirstTask + "\n" + prev : failedFirstTask,
    );
    onDraftReceived?.();
  }, [failedFirstTask, onDraftReceived]);
  const editor = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (input) sessionStorage.setItem(draftKey, input);
    else sessionStorage.removeItem(draftKey);
  }, [input, draftKey]);
  const [sending, setSending] = useState(false);
  const [sendError, setSendError] = useState<string | null>(null);
  const bottomRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({
      behavior:
        streamingText ||
        window.matchMedia?.("(prefers-reduced-motion: reduce)").matches
          ? "instant"
          : "smooth",
    });
  }, [messages.length, agent.id, streamingText]);

  const handleSend = async () => {
    const trimmed = input.trim();
    if (!trimmed || sending) return;
    setSending(true);
    setSendError(null);
    try {
      await onSendMessage(trimmed);
      if (sessionStorage.getItem(draftKey) === input)
        sessionStorage.removeItem(draftKey);
      setInput((current) => (current === input ? "" : current));
    } catch (e) {
      // Keep the draft intact so nothing the user typed is lost.
      setSendError(e instanceof Error ? e.message : String(e));
    } finally {
      setSending(false);
    }
  };

  const empty = messages.length === 0 && !activeRun;
  const fileInput = useRef<HTMLInputElement>(null);
  const runStatusLabel = !activeRun
    ? null
    : activeRun.status === "waiting_approval"
      ? "Waiting for your approval"
      : activeRun.status === "queued"
        ? "Queued"
        : "Working";

  return (
    <div
      className="conversation flex flex-1 flex-col min-w-0"
      data-empty={empty}
    >
      {/* Header */}
      <header className="flex items-center justify-between border-b border-black/[0.06] px-4 sm:px-6 py-3.5">
        <div className="flex items-center gap-3 min-w-0">
          <BudAvatar {...agent} />
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h2 className="truncate text-[15px] font-semibold text-ink">
                {agent.name}
              </h2>
              {runStatusLabel && (
                <span
                  className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium ${
                    activeRun?.status === "waiting_approval"
                      ? "bg-amber-50 text-amber-700"
                      : "bg-blue-50 text-blue-700"
                  }`}
                >
                  <span
                    className={`h-1.5 w-1.5 animate-pulse rounded-full ${
                      activeRun?.status === "waiting_approval"
                        ? "bg-amber-600"
                        : "bg-blue-600"
                    }`}
                  />
                  {runStatusLabel}
                </span>
              )}
              {!activeRun && agent.status === "needs_input" && (
                <span className="inline-flex items-center rounded-full bg-amber-50 px-2 py-0.5 text-[11px] font-medium text-amber-700">
                  Needs input
                </span>
              )}
            </div>
            <p className="truncate text-xs text-neutral-500">{agent.role}</p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <span
            className={`hidden sm:inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] font-medium ${
              runtime?.opencodeConnected
                ? "bg-emerald-50 text-emerald-700"
                : "bg-rose-50 text-rose-700"
            }`}
            title={
              runtime?.lastError ??
              `${runtime?.opencodeUrl ?? ""} ${runtime?.opencodeVersion ?? ""}`.trim()
            }
          >
            <span
              className={`h-1.5 w-1.5 rounded-full ${
                runtime?.opencodeConnected ? "bg-emerald-500" : "bg-rose-500"
              }`}
            />
            {runtime?.opencodeConnected
              ? "OpenCode Live"
              : "OpenCode Unreachable"}
          </span>

          <button
            onClick={() => void onTriggerDream()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-black/[0.08] bg-surface px-2.5 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-50"
            title="Consolidate recent conversations into this agent's long-term memory"
            aria-label="Consolidate memory"
          >
            <Sparkles className="h-3.5 w-3.5 text-brand" />
            <span className="hidden sm:inline">Consolidate</span>
          </button>

          <button
            onClick={onToggleInspector}
            className="inline-flex items-center rounded-lg border border-black/[0.08] bg-surface p-1.5 text-neutral-500 transition hover:bg-neutral-50 hover:text-neutral-800"
            title={inspectorOpen ? "Hide inspector" : "Show inspector"}
            aria-label={inspectorOpen ? "Hide inspector" : "Show inspector"}
            aria-expanded={inspectorOpen}
          >
            {inspectorOpen ? (
              <PanelRightClose className="h-4 w-4" />
            ) : (
              <PanelRightOpen className="h-4 w-4" />
            )}
          </button>
        </div>
      </header>
      {onOpenBackground && (
        <button
          onClick={onOpenBackground}
          className="text-xs text-brand py-2 bg-shell"
        >
          View background work in Runs →
        </button>
      )}

      {/* Messages */}
      <div className="transcript flex-1 overflow-y-auto px-4 sm:px-6 py-6">
        <div className="mx-auto flex max-w-2xl flex-col gap-4">
          {messages.map((msg) => {
            const isUser = msg.role === "user";
            const isError = msg.cardType === "error";
            const isCancelled = msg.cardType === "cancelled";
            return (
              <div
                key={msg.id}
                className={`flex flex-col ${isUser ? "items-end" : "items-start"}`}
              >
                {!isUser && msg.role === "assistant" && (
                  <div className="byline">
                    <BudAvatar {...agent} size={28} />
                    {agent.name}
                  </div>
                )}
                <div
                  className={`max-w-[85%] rounded-xl px-4 py-2.5 text-[14px] leading-relaxed ${
                    isUser
                      ? "bg-action text-white rounded-br-md whitespace-pre-wrap"
                      : isError
                        ? "bg-rose-50 text-rose-800 border border-rose-200 rounded-bl-md whitespace-pre-wrap"
                        : isCancelled
                          ? "bg-neutral-100 text-neutral-600 rounded-bl-md whitespace-pre-wrap"
                          : "text-ink !px-0"
                  }`}
                  role={isError ? "alert" : undefined}
                >
                  {isUser || isError || isCancelled ? (
                    msg.content
                  ) : (
                    <Markdown>{msg.content}</Markdown>
                  )}
                </div>

                {(msg.cardType === "digest" || msg.cardType === "routine") &&
                  msg.cardPayload && (
                    <div className="mt-2 w-full max-w-[85%] rounded-xl border border-black/[0.07] bg-surface p-4 shadow-xs">
                      <div className="flex items-center gap-2 text-xs font-semibold text-neutral-800">
                        <Clock className="h-3.5 w-3.5 text-brand" />
                        <span>
                          {String(msg.cardPayload.title ?? "Summary")}
                        </span>
                      </div>
                      {Array.isArray(msg.cardPayload.items) && (
                        <ul className="mt-2 space-y-1.5 text-xs text-neutral-600">
                          {(msg.cardPayload.items as string[]).map(
                            (item, idx) => (
                              <li key={idx} className="flex items-start gap-2">
                                <span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-neutral-400" />
                                <span>{item}</span>
                              </li>
                            ),
                          )}
                        </ul>
                      )}
                    </div>
                  )}

                {msg.cardType === "approval" && msg.cardPayload && (
                  <ApprovalCard
                    payload={msg.cardPayload}
                    onResolve={onResolveApproval}
                  />
                )}
              </div>
            );
          })}

          {/* Live streaming preview for the active run */}
          {activeRun && (
            <div className="flex flex-col items-start" aria-live="polite">
              <div className="max-w-[85%] rounded-xl rounded-bl-md border border-dashed border-black/15 bg-shell px-4 py-2.5 text-[14px] leading-relaxed text-ink">
                {streamingText ? (
                  <Markdown>{streamingText}</Markdown>
                ) : (
                  <span className="inline-flex items-center gap-2 text-neutral-500">
                    <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-blue-600" />
                    {activeRun.status === "queued"
                      ? "Queued…"
                      : activeRun.status === "waiting_approval"
                        ? "Paused — waiting for your approval below"
                        : "Working…"}
                  </span>
                )}
              </div>
              {activityNotes.length > 0 && (
                <div className="mt-1.5 flex flex-wrap gap-1">
                  {activityNotes.map((note, i) => (
                    <span
                      key={i}
                      className="rounded-md bg-black/[0.04] px-1.5 py-0.5 font-mono text-[10px] text-neutral-500"
                    >
                      {note}
                    </span>
                  ))}
                </div>
              )}
            </div>
          )}

          <div ref={bottomRef} />
        </div>
      </div>

      {/* Composer */}
      <div className="composer-area px-4 sm:px-6 pb-6 pt-2">
        {empty && (
          <section className="greeting">
            <div className="mini-sky">
              <BudAvatar {...agent} size={116} />
              <i className="shine s1" />
              <i className="shine s3" />
            </div>
            <p>{agent.name}</p>
            <h1>What’s on your mind?</h1>
          </section>
        )}
        {sendError && (
          <p
            role="alert"
            className="mx-auto mb-2 max-w-2xl text-xs text-rose-700"
          >
            {sendError.startsWith("Choose a UTF")
              ? sendError
              : "Couldn’t send: " +
                sendError +
                " — your draft is preserved below."}
          </p>
        )}
        <div className="mx-auto flex max-w-2xl items-end gap-2 rounded-xl composer border border-black/15 bg-surface p-3 transition focus-within:border-black/25 focus-within:bg-surface">
          <textarea
            ref={editor}
            rows={2}
            value={input}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={(e) => {
              if (
                e.key === "Enter" &&
                !e.shiftKey &&
                !e.nativeEvent.isComposing
              ) {
                e.preventDefault();
                void handleSend();
              }
            }}
            placeholder={`Message ${agent.name}…`}
            aria-label={`Message ${agent.name}`}
            className="min-w-0 max-h-36 flex-1 resize-none bg-transparent px-2.5 py-1.5 text-[14px] text-ink placeholder:text-neutral-400 focus:outline-none"
          />
          <div className="tools-row">
            <input
              type="file"
              accept="text/*,.json,.csv,.md,.log"
              hidden
              ref={fileInput}
              onChange={async (e) => {
                const file = e.target.files?.[0];
                e.target.value = "";
                if (!file) return;
                try {
                  if (file.size > 65536)
                    throw new Error("Choose a text file under 64 KiB.");
                  const text = new TextDecoder("utf-8", { fatal: true }).decode(
                    await file.arrayBuffer(),
                  );
                  if (text.includes("\0"))
                    throw new Error("Choose a plain text file.");
                  setInput(
                    (current) =>
                      current +
                      (current ? "\n\n" : "") +
                      "[" +
                      file.name +
                      "]\n" +
                      text +
                      "\n",
                  );
                  editor.current?.focus();
                  setSendError(null);
                } catch {
                  setSendError("Choose a UTF-8 text file up to 64 KiB.");
                }
              }}
            />
            <button
              className="clip"
              aria-label="Insert a text file into the draft"
              title="Insert a text file into the draft"
              onClick={() => fileInput.current?.click()}
            >
              <Paperclip size={17} />
            </button>
            {onPickModel && (
              <ModelPicker value={agent.model ?? ""} onPick={onPickModel} />
            )}
            <div className="flex-1" />
            {activeRun && (
              <button
                onClick={() => void onCancelRun(activeRun.id)}
                className="inline-flex h-8 items-center gap-1.5 rounded-xl border border-rose-200 bg-rose-50 px-2.5 text-xs font-medium text-rose-700 transition hover:bg-rose-100"
                title="Stop the running turn"
                aria-label="Stop the running turn"
              >
                <Square className="h-3.5 w-3.5" />
                Stop
              </button>
            )}
            <button
              onClick={() => void handleSend()}
              disabled={!input.trim() || sending}
              className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-brand text-white transition hover:opacity-90 disabled:opacity-30"
              title="Send message"
              aria-label="Send message"
            >
              <ArrowUp size={19} />
            </button>
          </div>
        </div>
        {empty && (
          <div className="quick-actions">
            {(
              [
                [
                  ListChecks,
                  "Plan my day",
                  "Help me prioritize these tasks for today: ",
                ],
                [
                  NotebookPen,
                  "Recall preferences",
                  "Summarize my saved preferences. Flag any gaps without guessing.",
                ],
                [CalendarClock, "Goals & routines", ""],
              ] as const
            ).map(([Icon, label, prompt]) => (
              <button
                key={label}
                className="flex w-full items-center gap-3 py-3 text-left text-sm font-medium hover:text-brand"
                onClick={() => {
                  if (!prompt) {
                    if (!inspectorOpen) onToggleInspector();
                    else
                      document
                        .querySelector<HTMLElement>("#Bud-details")
                        ?.focus();
                    return;
                  }
                  setInput((current) =>
                    current ? current + "\n" + prompt : prompt,
                  );
                  editor.current?.focus();
                }}
              >
                <Icon size={17} className="text-brand" />
                {label}
              </button>
            ))}
          </div>
        )}
        {activeRun && (
          <p className="mx-auto mt-1.5 max-w-2xl text-[11px] text-neutral-400">
            This Bud is working on your last message. You can keep typing. New
            messages queue behind it.
          </p>
        )}
      </div>
    </div>
  );
}

function ApprovalCard({
  payload,
  onResolve,
}: {
  payload: Record<string, unknown>;
  onResolve: (approvalId: string, approved: boolean) => Promise<void>;
}) {
  const approvalId = String(payload.approvalId ?? "");
  const status = String(payload.status ?? "pending");
  const title = String(payload.title ?? "Action Approval");
  const description = String(payload.description ?? "");

  return (
    <div className="mt-2 w-full max-w-[85%] rounded-xl border border-black/[0.08] bg-surface p-4 shadow-xs">
      <div className="flex items-start gap-2.5">
        <div className="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-amber-50 text-amber-600">
          <ShieldAlert className="h-4 w-4" />
        </div>
        <div className="min-w-0 flex-1">
          <p className="text-[13px] font-semibold text-neutral-900">{title}</p>
          <p className="mt-1 text-xs leading-relaxed text-neutral-500">
            {description}
          </p>
        </div>
      </div>

      {status === "pending" ? (
        <div className="mt-3.5 flex items-center gap-2">
          <button
            onClick={() => void onResolve(approvalId, false)}
            className="flex-1 rounded-xl border border-black/[0.1] bg-surface px-3 py-2 text-xs font-medium text-neutral-700 transition hover:bg-neutral-50"
            aria-label={`Deny: ${title}`}
          >
            Not now
          </button>
          <button
            onClick={() => void onResolve(approvalId, true)}
            className="flex-1 rounded-xl bg-action px-3 py-2 text-xs font-medium text-white transition hover:bg-neutral-800"
            aria-label={`Approve: ${title}`}
          >
            Allow
          </button>
        </div>
      ) : (
        <div className="mt-3 flex items-center gap-1.5 text-xs font-medium">
          {status === "approved" ? (
            <span className="inline-flex items-center gap-1 text-emerald-700">
              <Check className="h-3.5 w-3.5" /> Approved
            </span>
          ) : status === "expired" ? (
            <span className="inline-flex items-center gap-1 text-neutral-500">
              <Clock className="h-3.5 w-3.5" /> Expired — Bud told to skip
            </span>
          ) : (
            <span className="inline-flex items-center gap-1 text-neutral-500">
              <X className="h-3.5 w-3.5" /> Denied
            </span>
          )}
        </div>
      )}
    </div>
  );
}
