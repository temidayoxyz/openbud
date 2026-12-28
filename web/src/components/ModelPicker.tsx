import { useEffect, useRef, useState } from "react";
import { Check, ChevronDown, Layers3, Search, X, Terminal } from "lucide-react";
import { api } from "../api";

type Props = {
  value: string;
  models?: string[] | null;
  onPick: (id: string) => void | Promise<void>;
};
export function ModelPicker({ value, models, onPick }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [catalog, setCatalog] = useState<string[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [open, setOpen] = useState(false);
  const options = models === undefined ? catalog : models;
  useEffect(() => {
    if (!open || models !== undefined) return;
    let current = true;
    setCatalog(null);
    api
      .models()
      .then((list) => {
        if (current) setCatalog(list);
      })
      .catch(() => {
        if (current)
          setError(
            "OpenCode couldn’t list models. Check the connection in Settings.",
          );
      });
    return () => {
      current = false;
    };
  }, [open, models]);
  async function select(id: string) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      if (id !== value) await onPick(id);
      dialog.current?.close();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }
  const matches = Array.from(
    new Set(["", ...(value ? [value] : []), ...(options ?? [])]),
  ).filter((id) =>
    (id || "server default").toLowerCase().includes(query.trim().toLowerCase()),
  );
  return (
    <>
      <button
        type="button"
        className="model-pill"
        aria-haspopup="dialog"
        aria-label={"Choose model, " + (value || "Server default")}
        title={value || "Server default"}
        onClick={() => {
          setQuery("");
          setError("");
          setOpen(true);
          dialog.current?.showModal();
          field.current?.focus();
        }}
      >
        <Layers3 size={16} />
        <span>
          {value.split("/").slice(1).join("/") || value || "Server default"}
        </span>
        <ChevronDown size={14} />
      </button>
      <dialog
        ref={dialog}
        className="model-menu"
        aria-label="Choose model"
        onClose={() => setOpen(false)}
      >
        <div className="flex justify-between items-center">
          <h2>Choose model</h2>
          <button
            type="button"
            aria-label="Close model picker"
            onClick={() => dialog.current?.close()}
          >
            <X size={19} />
          </button>
        </div>
        <div className="model-search">
          <Search size={17} />
          <input
            ref={field}
            aria-label="Filter models"
            placeholder="Search models or providers"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                if (matches.length === 1) void select(matches[0]);
              }
            }}
          />
        </div>
        {models === undefined && (
          <p>
            Switching starts a fresh model session. Your chat history and saved
            memory stay here.
          </p>
        )}
        {error ? (
          <p role="alert">{error}</p>
        ) : !options ? (
          <p role="status">Discovering models…</p>
        ) : !matches.length ? (
          <p role="status">No matching models</p>
        ) : null}
        <div className="model-list">
          {matches.map((id) => (
            <button
              type="button"
              key={id}
              disabled={busy}
              onClick={() => select(id)}
              aria-pressed={value === id}
              title={id || "Server default"}
            >
              <span className="model-glyph">
                {id.startsWith("opencode/") ? (
                  <Terminal size={17} />
                ) : id ? (
                  id[0].toUpperCase()
                ) : (
                  <Layers3 size={16} />
                )}
              </span>
              <span>
                {id.split("/").slice(1).join("/") || id || "Server default"}
                <small>
                  {id.split("/")[0] || "Use OpenCode configuration"}
                </small>
              </span>
              {value === id && <Check size={17} />}
            </button>
          ))}
        </div>
      </dialog>
    </>
  );
}
