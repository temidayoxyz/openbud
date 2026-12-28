import { useState } from "react";
import { api } from "../api";

interface Field {
  question: string;
  options: { label: string; description?: string }[];
  custom?: boolean;
  multiple?: boolean;
}

export function QuestionCard({
  payload,
}: {
  payload: Record<string, unknown>;
}) {
  const id = String(payload.approvalId);
  const fields = payload.questions as Field[];
  const [selected, setSelected] = useState<string[][]>(() =>
    fields.map(() => []),
  );
  const [custom, setCustom] = useState<string[]>(() => fields.map(() => ""));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [submitted, setSubmitted] = useState<string[][] | null>();
  const answers = selected.map((choices, i) =>
    Array.from(new Set([...choices, custom[i].trim()].filter(Boolean))),
  );
  const recorded = (payload.answers as string[][] | undefined) ?? submitted;
  if (payload.status !== "pending" || submitted !== undefined) {
    return (
      <div className="question-card">
        {fields.map((field, i) => (
          <div key={i}>
            <strong>{field.question}</strong>
            <p>
              {recorded?.[i]?.join(", ") ??
                (payload.status === "expired" ? "Expired" : "Dismissed")}
            </p>
          </div>
        ))}
      </div>
    );
  }
  async function respond(value: string[][] | null) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await api.answerQuestion(id, value);
      setSubmitted(value);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Could not send your answer.");
    } finally {
      setBusy(false);
    }
  }
  return (
    <form
      className="question-card"
      onSubmit={(e) => {
        e.preventDefault();
        if (answers.every((row) => row.length)) void respond(answers);
      }}
    >
      {fields.map((field, i) => (
        <fieldset key={i} disabled={busy}>
          <legend>{field.question}</legend>
          {field.options.map(({ label, description }, j) => (
            <label key={j}>
              <input
                type={field.multiple ? "checkbox" : "radio"}
                name={id + "-" + i}
                checked={selected[i].includes(label)}
                onChange={(e) => {
                  const checked = e.currentTarget.checked;
                  if (!field.multiple)
                    setCustom((prev) =>
                      prev.map((text, index) => (index === i ? "" : text)),
                    );
                  setSelected((prev) =>
                    prev.map((choices, index) =>
                      index !== i
                        ? choices
                        : !field.multiple
                          ? [label]
                          : checked
                            ? [...choices, label]
                            : choices.filter((c) => c !== label),
                    ),
                  );
                }}
              />
              <span>
                {label}
                {description && <small>{description}</small>}
              </span>
            </label>
          ))}
          {field.custom !== false && (
            <input
              type="text"
              aria-label={"Custom answer for " + field.question}
              autoComplete="off"
              placeholder="Your answer"
              value={custom[i]}
              onChange={(e) => {
                const value = e.currentTarget.value;
                setCustom((prev) =>
                  prev.map((text, index) => (index === i ? value : text)),
                );
                if (value.trim() && !field.multiple)
                  setSelected((prev) =>
                    prev.map((choices, index) => (index === i ? [] : choices)),
                  );
              }}
            />
          )}
        </fieldset>
      ))}
      {error && <p role="alert">{error}</p>}
      <div className="flex justify-end items-center gap-4">
        <button
          disabled={busy}
          type="button"
          onClick={() => void respond(null)}
        >
          Dismiss and stop
        </button>
        <button
          disabled={busy || answers.some((row) => !row.length)}
          type="submit"
        >
          Send answers
        </button>
      </div>
    </form>
  );
}
