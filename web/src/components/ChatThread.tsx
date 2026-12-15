import { useEffect, useRef, useState } from "react";
import {
  ArrowUp,
  Check,
  PanelRightClose,
  PanelRightOpen,
  Sparkles,
  ShieldAlert,
  X,
  Clock,
} from "lucide-react";
import type { Agent, Message, RuntimeStatus } from "../types";

interface Props {
  agent: Agent;
  messages: Message[];
  runtime: RuntimeStatus | null;
  inspectorOpen: boolean;
  onToggleInspector: () => void;
  onSendMessage: (content: string) => Promise<void>;
  onResolveApproval: (approvalId: string, approved: boolean) => Promise<void>;
  onTriggerDream: () => Promise<void>;
}

export function ChatThread({
  agent,
  messages,
  runtime,
  inspectorOpen,
  onToggleInspector,
  onSendMessage,
  onResolveApproval,
  onTriggerDream,
}: Props) {
  const [input, setInput] = useState("");
  const [sending, setSending] = useState(false);
  const bottomRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages.length, agent.id]);

  const handleSend = async () => {
    const trimmed = input.trim();
    if (!trimmed || sending) return;
    setSending(true);
    setInput("");
    try {
      await onSendMessage(trimmed);
    } finally {
      setSending(false);
    }
  };

  return (
    <div className="flex flex-1 flex-col bg-white min-w-0">
      {/* Header */}
      <header className="flex items-center justify-between border-b border-black/[0.06] px-6 py-3.5">
        <div className="flex items-center gap-3 min-w-0">
          <div
            className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full text-base shadow-xs"
            style={{ backgroundColor: `${agent.avatarColor}20`, color: agent.avatarColor }}
          >
            {agent.avatarEmoji}
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h2 className="truncate text-[15px] font-semibold text-[#171717]">{agent.name}</h2>
              {agent.status === "working" && (
                <span className="inline-flex items-center gap-1 rounded-full bg-blue-50 px-2 py-0.5 text-[11px] font-medium text-blue-700">
                  <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-blue-600" />
                  Working
                </span>
              )}
              {agent.status === "needs_input" && (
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
                : "bg-neutral-100 text-neutral-600"
            }`}
            title={runtime?.lastError ?? runtime?.opencodeUrl}
          >
            <span
              className={`h-1.5 w-1.5 rounded-full ${
                runtime?.opencodeConnected ? "bg-emerald-500" : "bg-neutral-400"
              }`}
            />
            {runtime?.opencodeConnected ? "OpenCode Live" : "Local Fallback"}
          </span>

          <button
            onClick={onTriggerDream}
            className="inline-flex items-center gap-1.5 rounded-lg border border-black/[0.08] bg-white px-2.5 py-1.5 text-xs font-medium text-neutral-700 transition hover:bg-neutral-50"
            title="Consolidate recent interactions into memory/learnings.md"
          >
            <Sparkles className="h-3.5 w-3.5 text-[#7C5CFF]" />
            Dream
          </button>

          <button
            onClick={onToggleInspector}
            className="rounded-lg p-1.5 text-neutral-500 transition hover:bg-neutral-100 hover:text-neutral-800"
            title={inspectorOpen ? "Hide inspector" : "Show inspector"}
          >
            {inspectorOpen ? (
              <PanelRightClose className="h-4 w-4" />
            ) : (
              <PanelRightOpen className="h-4 w-4" />
            )}
          </button>
        </div>
      </header>

      {/* Messages */}
      <div className="flex-1 overflow-y-auto px-6 py-6">
        <div className="mx-auto flex max-w-2xl flex-col gap-4">
          {messages.length === 0 && (
            <div className="rounded-2xl border border-dashed border-black/10 bg-[#FAF9F7] p-8 text-center">
              <div className="mx-auto mb-3 flex h-12 w-12 items-center justify-center rounded-full bg-white text-2xl shadow-xs">
                {agent.avatarEmoji}
              </div>
              <p className="text-sm font-medium text-neutral-800">Start a conversation with {agent.name}</p>
              <p className="mt-1 text-xs text-neutral-500">{agent.role}</p>
            </div>
          )}

          {messages.map((msg) => {
            const isUser = msg.role === "user";
            return (
              <div
                key={msg.id}
                className={`flex flex-col ${isUser ? "items-end" : "items-start"}`}
              >
                <div
                  className={`max-w-[85%] rounded-2xl px-4 py-2.5 text-[14px] leading-relaxed whitespace-pre-wrap ${
                    isUser
                      ? "bg-[#171717] text-white rounded-br-md"
                      : "bg-[#F3F2EF] text-[#171717] rounded-bl-md"
                  }`}
                >
                  {msg.content}
                </div>

                {/* Inline Digest / Routine Card (Dot & Spark style) */}
                {(msg.cardType === "digest" || msg.cardType === "routine") && msg.cardPayload && (
                  <div className="mt-2 w-full max-w-[85%] rounded-2xl border border-black/[0.07] bg-white p-4 shadow-xs">
                    <div className="flex items-center gap-2 text-xs font-semibold text-neutral-800">
                      <Clock className="h-3.5 w-3.5 text-[#7C5CFF]" />
                      <span>{String(msg.cardPayload.title ?? "Summary")}</span>
                    </div>
                    {Array.isArray(msg.cardPayload.items) && (
                      <ul className="mt-2 space-y-1.5 text-xs text-neutral-600">
                        {(msg.cardPayload.items as string[]).map((item, idx) => (
                          <li key={idx} className="flex items-start gap-2">
                            <span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-neutral-400" />
                            <span>{item}</span>
                          </li>
                        ))}
                      </ul>
                    )}
                  </div>
                )}

                {/* Inline Approval Card (Duet & Muse style) */}
                {msg.cardType === "approval" && msg.cardPayload && (
                  <ApprovalCard
                    payload={msg.cardPayload}
                    onResolve={onResolveApproval}
                  />
                )}
              </div>
            );
          })}
          <div ref={bottomRef} />
        </div>
      </div>

      {/* Composer */}
      <div className="border-t border-black/[0.06] bg-white px-6 py-4">
        <div className="mx-auto flex max-w-2xl items-end gap-2 rounded-2xl border border-black/[0.1] bg-[#FAF9F7] p-2 focus-within:border-black/25 focus-within:bg-white transition">
          <textarea
            rows={1}
            value={input}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                void handleSend();
              }
            }}
            placeholder={`Message ${agent.name}...`}
            className="max-h-36 flex-1 resize-none bg-transparent px-2.5 py-1.5 text-[14px] text-[#171717] placeholder:text-neutral-400 focus:outline-none"
          />
          <button
            onClick={() => void handleSend()}
            disabled={!input.trim() || sending}
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl bg-[#171717] text-white transition hover:bg-neutral-800 disabled:opacity-30"
            title="Send message"
          >
            <ArrowUp className="h-4 w-4" />
          </button>
        </div>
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
    <div className="mt-2 w-full max-w-[85%] rounded-2xl border border-black/[0.08] bg-white p-4 shadow-xs">
      <div className="flex items-start gap-2.5">
        <div className="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-amber-50 text-amber-600">
          <ShieldAlert className="h-4 w-4" />
        </div>
        <div className="min-w-0 flex-1">
          <p className="text-[13px] font-semibold text-neutral-900">{title}</p>
          <p className="mt-1 text-xs leading-relaxed text-neutral-500">{description}</p>
        </div>
      </div>

      {status === "pending" ? (
        <div className="mt-3.5 flex items-center gap-2">
          <button
            onClick={() => void onResolve(approvalId, false)}
            className="flex-1 rounded-xl border border-black/[0.1] bg-white px-3 py-2 text-xs font-medium text-neutral-700 transition hover:bg-neutral-50"
          >
            Not now
          </button>
          <button
            onClick={() => void onResolve(approvalId, true)}
            className="flex-1 rounded-xl bg-[#171717] px-3 py-2 text-xs font-medium text-white transition hover:bg-neutral-800"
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
