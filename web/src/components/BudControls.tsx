import { useState, useEffect, useRef } from "react";
import { SlidersHorizontal, Folder, FileText, X } from "lucide-react";
import { req, api } from "../api";
import type { Run } from "../types";

type Policy = {
  notifications: boolean;
  learn: boolean;
  followUps: boolean;
  quietStart: number;
  quietEnd: number;
  timezone: string;
  files: string;
};
type Profile = {
  controls: Policy;
  workspace: string;
  watch?: { path: string; routine: string };
  routines: { id: string; title: string }[];
  preferences: { topic: string; value: string; proposal?: string }[];
  followups: { id: string; title: string; due: number }[];
};
type Listing = {
  entries?: { directory: boolean; name: string }[];
  content?: string;
  truncated?: boolean;
};
type Runtime = { available: boolean; installed: boolean; version: string };

export function RuntimeInstall({
  refresh,
  connected,
}: {
  refresh: () => Promise<void>;
  connected?: boolean;
}) {
  const [info, setInfo] = useState<Runtime>();
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const url = "/runtime/managed";
  useEffect(() => {
    req<Runtime>(url)
      .then(setInfo)
      .catch(() =>
        setStatus("Installer unavailable. Check your connection to OpenBud."),
      );
  }, []);
  async function install() {
    setBusy(true);
    setStatus("");
    try {
      setInfo(await req<Runtime>(url, { method: "POST" }));
      if (connected) setStatus("Restart OpenBud to use the managed version.");
      else await refresh();
    } catch (e) {
      setStatus(String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="my-3 text-sm space-y-2">
      {info?.available &&
        (info.installed ? (
          <p>Managed OpenCode {info.version} installed</p>
        ) : (
          <>
            <button
              className="font-semibold text-brand"
              disabled={busy}
              onClick={install}
            >
              {busy
                ? "Downloading and verifying…"
                : "Install OpenCode " + info.version}
            </button>
            <p className="text-xs text-neutral-500">
              Downloads a verified copy from npm for this account. OpenBud will
              prefer this version over your system CLI.
            </p>
          </>
        ))}
      {status && <p role="status">{status}</p>}
    </div>
  );
}

function Files({
  base,
  preview,
  data,
  watch,
}: {
  base: string;
  preview: boolean;
  data: Profile;
  watch: (path: string, routine: string) => void;
}) {
  const [routine, setRoutine] = useState("");
  const [path, setPath] = useState("");
  const [listing, setListing] = useState<Listing>();
  const [error, setError] = useState("");
  useEffect(() => {
    let active = true;
    setListing(undefined);
    setError("");
    req<Listing>(base + "/files?path=" + encodeURIComponent(path))
      .then((result) => {
        if (active) setListing(result);
      })
      .catch((e) => {
        if (active) setError(String(e));
      });
    return () => {
      active = false;
    };
  }, [base, path]);
  return (
    <div className="mt-3 break-all">
      {path && (
        <button onClick={() => setPath(path.split("/").slice(0, -1).join("/"))}>
          ← Up one level
        </button>
      )}
      <p className="my-2 font-mono text-xs">/{path}</p>
      {error ? (
        <p role="alert">{error}</p>
      ) : !listing ? (
        <p role="status">Reading…</p>
      ) : listing.content !== undefined ? (
        <>
          <pre className="overflow-auto max-h-64 text-xs">
            {listing.content}
          </pre>
          {data.routines.length ? (
            <>
              <label className="mt-4">
                Run on file change
                <select
                  value={routine}
                  onChange={(e) => setRoutine(e.target.value)}
                >
                  <option value="">Select a routine</option>
                  {data.routines.map((r) => (
                    <option key={r.id} value={r.id}>
                      {r.title}
                    </option>
                  ))}
                </select>
              </label>
              <p>
                Also run this routine when the file changes, at most once a
                minute. Keep the file outside the routine’s outputs to avoid
                loops.
              </p>
              <button disabled={!routine} onClick={() => watch(path, routine)}>
                {data.watch ? "Replace watch" : "Watch this file"}
              </button>
            </>
          ) : (
            <p>Enable a routine to watch this file for changes.</p>
          )}
        </>
      ) : (
        <>
          {listing.entries?.length === 0 && <p>No visible files</p>}
          {listing.entries?.map((item) => (
            <button
              key={item.name}
              disabled={!item.directory && !preview}
              className="flex items-center gap-2 w-full text-left py-1 disabled:opacity-70"
              onClick={() =>
                setPath([path, item.name].filter(Boolean).join("/"))
              }
            >
              {item.directory ? <Folder size={16} /> : <FileText size={16} />}
              {item.name}
            </button>
          ))}
          {listing.truncated && <p>Showing 500 entries</p>}
        </>
      )}
    </div>
  );
}

export function BudControls({ id, name }: { id: string; name: string }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [data, setData] = useState<Profile>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const base = "/agents/" + id;
  async function load(method = "GET", body?: unknown) {
    setError("");
    setBusy(true);
    try {
      setData(
        await req<Profile>(base + "/controls", {
          method,
          body: JSON.stringify(body),
        }),
      );
    } catch (e) {
      if (method === "PUT") setData(data);
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  const c = data?.controls;
  const change = (patch: Partial<Policy>) => {
    if (!data) return;
    const controls = { ...data.controls, ...patch };
    if (patch.files === undefined) setData({ ...data, controls });
    void load("PUT", controls);
  };
  const decide = (action: string, key: string) => load("POST", { action, key });
  return (
    <>
      <button
        className="flex gap-2 justify-center items-center text-brand text-sm font-medium"
        onClick={() => {
          dialog.current?.showModal();
          setData(undefined);
          void load();
        }}
      >
        <SlidersHorizontal size={16} />
        Memory, alerts & files
      </button>
      <dialog
        className="bud-controls"
        ref={dialog}
        aria-labelledby="policy-title"
        onClose={() => setData(undefined)}
      >
        <header className="flex items-center justify-between">
          <h2 id="policy-title" className="text-lg font-semibold">
            {name} · Personal settings
          </h2>
          <button
            aria-label="Close personal settings"
            onClick={() => dialog.current?.close()}
          >
            <X size={20} />
          </button>
        </header>
        {error && <p role="alert">{error}</p>}
        {busy && !c && <p role="status">Loading…</p>}
        {data && c && (
          <fieldset disabled={busy}>
            <section>
              <label>
                <input
                  type="checkbox"
                  checked={c.learn}
                  onChange={() => change({ learn: !c.learn })}
                />
                Learn preferences from chat
              </label>
              <p>
                Save direct statements like “I prefer short replies” locally and
                include them in future prompts. Turning this off stops learning
                and recall. Chat history stays intact.
              </p>
              {data.preferences.map((p) => (
                <div key={p.topic} className="mt-3">
                  {p.value}
                  {p.proposal && (
                    <div className="mt-1">
                      Proposed change · {p.proposal}
                      <div className="flex gap-4">
                        <button onClick={() => decide("accept", p.topic)}>
                          Use new
                        </button>
                        <button onClick={() => decide("keep", p.topic)}>
                          Keep current
                        </button>
                      </div>
                    </div>
                  )}
                  <button
                    className="block"
                    onClick={() => decide("forget", p.topic)}
                  >
                    Forget
                  </button>
                </div>
              ))}
            </section>
            <section>
              <label>
                <input
                  type="checkbox"
                  checked={c.followUps}
                  onChange={() => change({ followUps: !c.followUps })}
                />
                Follow up in Tasks
              </label>
              <p>
                Check in after a day on goals and commitments like “I plan to…”
                or use “Remind me in 10 minutes…” in chat. Turning this off
                pauses pending reminders.
              </p>
              {data.followups.map((f) => (
                <div key={f.id} className="my-2">
                  {f.title}
                  <p>{new Date(f.due * 1000).toLocaleString()}</p>
                  <button onClick={() => decide("dismiss", f.id)}>
                    Dismiss
                  </button>
                </div>
              ))}
              <label className="mt-4">
                <input
                  type="checkbox"
                  checked={c.notifications}
                  onChange={() => change({ notifications: !c.notifications })}
                />
                Send desktop notifications
              </label>
              <p>
                Requires the desktop app running and OS permission. Alerts cover
                approvals, failures, routine results and follow-ups.
              </p>
              <div className="flex gap-3 flex-wrap mt-4">
                {(["quietStart", "quietEnd"] as const).map((key) => (
                  <label key={key}>
                    {key === "quietStart" ? "Quiet from" : "Until"}
                    <select
                      value={c[key]}
                      onChange={(e) =>
                        change({ [key]: Number(e.target.value) })
                      }
                    >
                      {Array.from({ length: 24 }, (_, i) => (
                        <option key={i} value={i}>
                          {String(i).padStart(2, "0")}:00
                        </option>
                      ))}
                    </select>
                  </label>
                ))}
              </div>
              <p>
                {c.timezone} · Equal times disable quiet hours. Alerts are muted
                and follow-ups wait.
              </p>
              <button
                onClick={() =>
                  change({
                    timezone: Intl.DateTimeFormat().resolvedOptions().timeZone,
                  })
                }
              >
                Use device time zone
              </button>
            </section>
            <section>
              <label>
                Workspace browser
                <select
                  value={c.files}
                  onChange={(e) => change({ files: e.target.value })}
                >
                  <option value="off">Off</option>
                  <option value="browse">List names</option>
                  <option value="preview">Preview text</option>
                </select>
              </label>
              <p>{data.workspace}</p>
              <p>
                Read-only. Text previews up to 128 KiB. OpenCode tool
                permissions are separate.
              </p>
              {data.watch && (
                <div className="mt-3">
                  Watching {data.watch.path} ·{" "}
                  {data.routines.find((r) => r.id === data.watch?.routine)
                    ?.title ?? "Paused"}
                  <br />
                  <button onClick={() => decide("watch", "")}>
                    Stop watching
                  </button>
                </div>
              )}
              {c.files !== "off" && (
                <Files
                  key={c.files}
                  data={data}
                  watch={(key, routine) =>
                    load("POST", { action: "watch", key, routine })
                  }
                  base={base}
                  preview={c.files === "preview"}
                />
              )}
            </section>
          </fieldset>
        )}
      </dialog>
    </>
  );
}

export function ReviewRun({
  run,
  open,
}: {
  run: Run;
  open: (id: string) => void;
}) {
  const [original, setOriginal] = useState("");
  const [remaining, setRemaining] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function review() {
    setError("");
    setBusy(true);
    try {
      if (!original) {
        setOriginal(
          (await req<{ request: string }>("/runs/" + run.id + "/checkpoint"))
            .request,
        );
        return;
      }
      await api.sendMessage(
        run.agentId,
        "An earlier run was interrupted. The following is context only. Do not replay it or repeat previous actions.\n" +
          JSON.stringify(original) +
          "\nCheck current state first. Only perform this remaining work:\n" +
          remaining.trim(),
      );
      open(run.agentId);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="setup mt-3 text-sm">
      {original && (
        <>
          <p className="max-h-40 overflow-auto whitespace-pre-wrap break-words">
            {original}
          </p>
          <p className="my-2">
            Check Events and any external changes first. This starts a new chat
            turn. Paused routines stay paused.
          </p>
          <label>
            Remaining work
            <textarea
              value={remaining}
              onChange={(e) => setRemaining(e.target.value)}
            />
          </label>
        </>
      )}
      {error && <p role="alert">{error}</p>}
      <button
        className="text-brand font-medium mt-2"
        disabled={busy || (!!original && !remaining.trim())}
        onClick={review}
      >
        {original ? "Send reviewed instructions" : "Review interrupted request"}
      </button>
    </div>
  );
}
