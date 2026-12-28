# Running and maintaining OpenBud

[Back to OpenBud](../README.md) · [Architecture](../ARCHITECTURE.md) · [Release process](releases/README.md)

## Run from source

Use stable Rust 1.89 or later, Node.js 24 and pnpm 10. Run these commands from the repository root. Build the frontend first because the server embeds the contents of `web/dist`.

```sh
pnpm --dir web install --frozen-lockfile
pnpm --dir web build
cargo run --locked -p openbud-server
```

Open [127.0.0.1:4098](http://127.0.0.1:4098). For live frontend changes, leave the server running and run `pnpm --dir web dev` in another terminal. Vite serves the UI on port 5173 and proxies API requests to port 4098 by default. Rebuild the frontend and restart Cargo to update the embedded UI.

For unattended use, build with `cargo build --release --locked` and run `target/release/openbud-server` as an unprivileged user. Give it a fixed working directory, persistent data directory and access to its own OpenCode configuration. Keep the host awake and port 4098 private.

## Desktop builds

Install the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) and Tauri v2 CLI. Install the web dependencies as above. Stop the standalone server before launching the desktop app.

```sh
cd src-tauri
cargo tauri dev
# To produce native bundles after quitting the development app
cargo tauri build
```

Desktop uses an explicit `OPENBUD_DATA_DIR`, then an existing `./.openbud/openbud.db`, otherwise the platform app data directory with a dedicated workspace. Set an absolute data path to share a database between modes and stop the other process first. Closing the main window hides it to the tray. Quit stops the runtime. Validate native behavior on your platform.

## OpenCode installation

Choose **Install OpenCode 1.19.6** in setup or Settings, or use your own
[OpenCode CLI](https://opencode.ai/docs/). Installation is optional. The installer
downloads the platform package from npm over HTTPS and checks a bundled SHA-512
digest before extracting the executable. Supported targets are glibc Linux,
Windows and macOS on x64 or ARM64. The Linux build here was tested on x64.

The managed CLI lives under `~/.openbud-runtime/1.19.6/<package>/opencode`
(on Windows use `%LOCALAPPDATA%\.openbud-runtime` and `opencode.exe`).
Run that binary with `auth login` if your provider requires authentication.
The installer does not modify PATH or replace another CLI. Set `OPENCODE_BIN`
to override discovery. Restart a running server after switching versions.
Each OpenBud build offers its reviewed pin. Updates require a new pin and an
explicit install. There is no unattended download of an arbitrary latest build.

### Prompt rejected with HTTP 400

OpenBud 2.0.0 can connect to OpenCode 2.6.7 and list models but fail to send a message. Check the runtime in Settings. The original installer expects OpenCode 1.19.6. To use that version, choose **Install OpenCode 1.19.6**, quit OpenBud completely and relaunch. An explicit `OPENCODE_BIN` or an already running server on `OPENCODE_PORT` takes precedence. Leave other servers running by assigning OpenBud a free OpenCode port.

The updated source supports both request formats. It switches once on a specific missing-field validation error and remembers the accepted format per server. It never switches models automatically. Retry a failed chat message manually. Keep the existing Bud and its history.

## Configuration

These defaults apply to the standalone server. Set overrides before starting OpenBud.

| Variable | Default | Meaning |
|---|---|---|
| `OPENBUD_PORT` | `4098` | HTTP API/UI port |
| `OPENCODE_PORT` | `4096` | Port of the default-workspace OpenCode server (pool allocates upward) |
| `OPENBUD_DATA_DIR` | `./.openbud` | Database, memory, token file, OpenCode logs |
| `OPENBUD_MODEL` | Server default | Fallback provider/model for Buds without a pinned model |
| `OPENCODE_BIN` | *(auto-resolved)* | Explicit path to the `opencode` executable |

## Data locations

- Database: `<data-dir>/openbud.db` (SQLite WAL, schema v2, versioned migrations that
  preserve existing data — back up `.openbud/` before upgrading major versions).
- Memory: `<data-dir>/memory/*.md` (shared) and `<data-dir>/memory/agents/<id>/*.md`.
- API token (per launch): `<data-dir>/api-token.txt`.
- OpenCode server logs: `<data-dir>/opencode.log` / `opencode-<port>.log`.

## Personal settings and recovery

Open the Bud inspector and choose **Memory, alerts & files**. New Buds start with all four optional permissions off.

- **Learn preferences** recognizes short, explicit English statements such as “I prefer short replies” and “My favorite color is blue.” Conflicting values wait for review. Forget removes the preference record. Previous chat, model sessions and Markdown memory are separate.
- **Follow up in Tasks** schedules a check-in after a day for active goals and statements such as “I plan to review the budget.” Use “Remind me in 30 minutes to stretch” for relative reminders in minutes, hours or days. Check the pending list to confirm recognition or dismiss a reminder. These rules run locally. A follow-up creates a task and never authorizes a tool call.
- **Desktop notifications** use generic text for approvals, failed runs, completed routines and follow-ups. Click to open OpenBud where supported. Set the quiet window in UTC or choose the device zone. Equal hours disable it. Alerts are muted during quiet hours. Follow-ups wait until the next eligible scan. Scheduled routines keep their own times.
- **Workspace browser** lists names or previews UTF-8 text up to 128 KiB. Select a file and an enabled routine to run it on content changes in addition to its normal schedule. One watch per Bud, polled every 15 seconds, limited to one trigger per minute. Keep the watched file outside routine outputs. Removing preview permission or changing workspace removes the watch. The browser is read-only. OpenCode has separate tool rules.
- **Runs** shows work that may have reached OpenCode before a restart. Inspect its events and external effects, open **Review interrupted request**, and state what remains. The action starts a new chat turn. Re-enable paused routines separately after review. Legacy runs without saved requests can still be inspected.

## Operating requirements

- Live agent quality/latency depends entirely on your OpenCode models and config.
  Whether shell/file actions trigger approval prompts depends on your OpenCode
  permission configuration. The integration test explicitly configures `bash` to ask.
- Native alerts require the desktop process, a notification service and OS permission. A browser alone has in-app updates.
- Background autonomy requires the app process to be alive (tray mode on desktop).
  Nothing runs while the computer is off. Overdue routines fire once on next launch.

## Architecture

```
openbud (Cargo workspace)
├─ crates/openbud-core        Engine: durable runs + streaming OpenCode pool,
│                             scoped memory + dreaming, scheduler, approvals
├─ crates/openbud-server      Axum HTTP/SSE API + embedded SPA (rust-embed)
├─ web/                       React 19 + TypeScript + Tailwind UI
└─ src-tauri/                 Tauri v2 desktop wrapper (tray, same server core)
```

- **Runs** (`runs` + `run_events` tables) are the unit of work. Chat turns and routine
  executions share one lifecycle: queued → running → (waiting approval) → succeeded /
  failed / interrupted / cancelled. At startup, only requests known to be unsent are requeued.
  Review uncertain work under Runs before giving new instructions.
- **OpenCode integration** uses the v2 streaming API (`/api/session`, async
  `/prompt`, `/api/event`, `/interrupt`, permission and question replies). There is no blocking
  60-second prompt path and **no silent fallback**: if OpenCode is unreachable, the run
  fails with a recorded, visible error.
- **Server pool**: one `opencode serve` per workspace directory, spawned and supervised
  by OpenBud (health reprobe every 15s, automatic respawn after crashes, per-server
  passwords via `OPENCODE_SERVER_PASSWORD`). After the managed copy, OpenBud searches
  PATH (`.exe`/`.cmd`/`.bat`), `%APPDATA%\npm`, and `~/.opencode/bin`. Override with
  `OPENCODE_BIN`.
- **Questions and approvals** appear in Chat and Tasks. Submit single choices, multiple choices or custom answers where offered. Only **Allow once** grants a requested tool permission. Denying, dismissing or leaving a request unanswered for 10 minutes stops the turn. A browser reload restores a pending form. A server restart expires it and leaves interrupted work for review in Runs.
- **Memory**: file-backed, in two scopes — shared user files and per-agent files under
  `memory/agents/<agent-id>/`. Prompts receive a *ranked, bounded* selection (relevance
  + recency + scope, with provenance), for chats and routines alike. **Dreaming** is a
  real model-backed consolidation (dedupe + `> CONFLICT:` surfacing, bounded growth),
  run manually or automatically after 6 new user turns.
- **Scheduling**: interval or daily-at-time in any IANA timezone. Use exponential-backoff
  retries (3 attempts), overlap protection, and webhook-style triggers
  (`POST /api/triggers/{id}/fire`) that don't perturb the schedule. Goal progress can be
  updated manually or reported by routines (`<goal title> … NN%` in the reply, audited).

## Security model

- The HTTP API binds to `127.0.0.1` only. All `/api` routes except same-origin
  `GET /api/bootstrap` require a per-launch token (`x-openbud-token` header. SSE uses
  `?token=`). The token is also written to `<data-dir>/api-token.txt` for local tooling.
- Browser requests with a **foreign Origin are rejected (403)** — a random website
  cannot drive your local agent. Same-origin embedded UI, the Vite dev server
  (5173, proxied), and non-browser local clients (token required) are accepted.
- The **kill switch** pauses all autonomous (scheduled/triggered) work and **fails
  closed** on database errors. Manually started conversations keep working. In-flight
  turns finish (the switch gates new autonomous starts, it does not force-kill runs).
- OpenCode servers spawned by OpenBud each get their own random password. File/memory
  writes by the memory API are restricted to four files per scope. OpenCode tools use their own permission rules. Tools may access files outside the workspace.

## Verification

Build the web assets before Cargo. From the repository root run the following checks.

```sh
pnpm --dir web test
pnpm --dir web build
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
# Linux, Python 3.11+, real OpenCode CLI and a loopback test model
OPENCODE_BIN="$(command -v opencode)" python3 qa/runtime_smoke.py
OPENCODE_BIN="$(command -v opencode)" python3 qa/recovery_smoke.py
# Requires native desktop development libraries
cargo check --manifest-path src-tauri/Cargo.toml
```

The acceptance script creates temporary configuration and data, restarts the actual server and waits for a 60-second routine. Use an isolated test machine. It is a contract test, not a benchmark of model intelligence.

### Browser acceptance

With a release build, Python Playwright, Chromium and an absolute `OPENCODE_BIN`, run `python3 qa/browser_smoke.py`. Optionally set `CHROMIUM` to the executable, `AXE_JS` to a local axe-core script and `SCREENSHOTS` to a private output directory. The harness creates a temporary home and a loopback model. It switches models through the real picker and checks that inserting a text file only changes the draft. See [DESIGN.md](../DESIGN.md) and [IMPLEMENTATION.md](../IMPLEMENTATION.md) for UI conventions and verification boundaries.

Run `python3 qa/interaction_smoke.py` with the same environment to exercise structured questions, ordered answers, reload, dismissal, cancellation, restart and per-command approval. It uses a temporary workspace and a loopback model that requests a harmless `printf openbud-ok` command. The model is a fixture. The server, OpenCode, browser and shell are real.
