import { useEffect, useRef, useState } from "react";
import { ArrowUpRight, Download, Search, X } from "lucide-react";
import type { Message } from "../types";

function excerpt(content: string, query: string) {
  const start = Math.max(0, content.toLocaleLowerCase().indexOf(query) - 28);
  return (start ? "…" : "") + content.slice(start, start + 150);
}

export function History({
  messages,
  name,
  onClose,
}: {
  messages: Message[];
  name: string;
  onClose: () => void;
}) {
  const [search, setSearch] = useState("");
  const [limit, setLimit] = useState(40);
  const input = useRef<HTMLInputElement>(null);
  const query = search.trim().toLocaleLowerCase();
  const results = messages
    .filter(
      (m) => m.content.trim() && m.content.toLocaleLowerCase().includes(query),
    )
    .reverse();
  useEffect(() => {
    input.current?.focus();
  }, []);
  function jump(id: string) {
    if (window.matchMedia("(max-width:1023px)").matches) onClose();
    requestAnimationFrame(() => {
      const target = document.getElementById("message-" + id);
      if (!target) return;
      target.focus({ preventScroll: true });
      target.scrollIntoView({ block: "center" });
      target.animate(
        [
          { background: "var(--color-selection)" },
          { background: "transparent" },
        ],
        {
          duration: window.matchMedia("(prefers-reduced-motion:reduce)").matches
            ? 0
            : 1600,
        },
      );
    });
  }
  function download() {
    const text = messages
      .map((m) =>
        [
          new Date(m.createdAt).toLocaleString(),
          m.role === "assistant" ? name : m.role === "user" ? "You" : "System",
          m.content,
        ].join("\n"),
      )
      .join("\n\n");
    const url = URL.createObjectURL(
      new Blob([text], { type: "text/plain;charset=utf-8" }),
    );
    const a = document.createElement("a");
    a.href = url;
    a.download = "OpenBud-" + name.replace(/[^a-zA-Z0-9_-]/g, "_") + ".txt";
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 30000);
  }
  return (
    <section aria-label="Chat history" className="past">
      <div className="past-search">
        <Search size={16} />
        <input
          type="search"
          ref={input}
          placeholder="Search messages"
          aria-label="Search messages"
          value={search}
          onChange={(e) => {
            setSearch(e.target.value);
            setLimit(40);
          }}
        />
        {search && (
          <button
            onClick={() => {
              setSearch("");
              input.current?.focus();
            }}
            aria-label="Clear search"
          >
            <X size={15} />
          </button>
        )}
      </div>
      <div className="past-meta">
        <span role="status">
          {results.length}{" "}
          {query
            ? results.length === 1
              ? "match"
              : "matches"
            : results.length === 1
              ? "message"
              : "messages"}
        </span>
        <button
          onClick={download}
          disabled={!messages.length}
          aria-label="Export chat as text"
          title="Download all messages as text"
        >
          <Download size={14} /> Export chat
        </button>
      </div>
      {!results.length && (
        <p className="text-sm text-neutral-500">
          {query ? "No matches" : "No messages yet"}
        </p>
      )}
      {results.slice(0, limit).map((m, i) => {
        const date = new Date(m.createdAt);
        const day = date.toLocaleDateString(undefined, {
          month: "short",
          day: "numeric",
          year: "numeric",
        });
        return (
          <div key={m.id}>
            {(!i ||
              date.toDateString() !==
                new Date(results[i - 1].createdAt).toDateString()) && (
              <h3>{day}</h3>
            )}
            <button className="past-item" onClick={() => jump(m.id)}>
              <span>
                {m.role === "user"
                  ? "You"
                  : m.role === "assistant"
                    ? name
                    : "System"}
                <time dateTime={m.createdAt}>
                  {date.toLocaleTimeString(undefined, {
                    hour: "numeric",
                    minute: "2-digit",
                  })}
                </time>
                <ArrowUpRight size={14} />
              </span>
              <span>{excerpt(m.content, query)}</span>
            </button>
          </div>
        );
      })}
      {limit < results.length && (
        <button
          className="text-sm text-brand py-2"
          onClick={() => setLimit((n) => n + 40)}
        >
          Show more
        </button>
      )}
    </section>
  );
}
