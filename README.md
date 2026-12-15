# OpenBud

A local-first **persistent AI companion** built in **Rust** on top of the **OpenCode**
runtime (`opencode serve`), available both as a single-binary **local web app** and a
**Tauri v2 desktop app**.

OpenBud is the product layer — identity, memory, scheduling, approvals, and visibility —
while OpenCode is the execution engine that actually runs models and tools. Every unit of
work (a chat turn, a scheduled routine, a triggered job) is a **durable run**: persisted,
streamed live, interruptible by approvals, and recovered honestly after restarts.

[![CI](https://github.com/temidayoxyz/openbud/actions/workflows/ci.yml/badge.svg)](https://github.com/temidayoxyz/openbud/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/temidayoxyz/openbud)](https://github.com/temidayoxyz/openbud/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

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
  failed / interrupted / cancelled. Boot reconciliation marks anything left mid-flight
  as `interrupted` — the UI never pretends otherwise.
- **OpenCode integration** uses the v2 streaming API (`/api/session`, async
  `/prompt`, `/api/event`, `/interrupt`, permission replies). There is no blocking
  60-second prompt path and **no silent fallback**: if OpenCode is unreachable, the run
  fails with a recorded, visible error.
- **Server pool**: one `opencode serve` per workspace directory, spawned and supervised
  by OpenBud (health reprobe every 15s, automatic respawn after crashes, per-server
  passwords via `OPENCODE_SERVER_PASSWORD`). The `opencode` binary is resolved across
  PATH (`.exe`/`.cmd`/`.bat`), `%APPDATA%\npm`, and `~/.opencode/bin`; override with
  `OPENCODE_BIN`.
- **Approvals**: OpenCode `permission.asked` events pause the run, surface an approval
  card, and resume/reject only when your decision is actually delivered back. Decisions
  expire after 10 minutes (auto-reject).
- **Memory**: file-backed, in two scopes — shared user files and per-agent files under
  `memory/agents/<agent-id>/`. Prompts receive a *ranked, bounded* selection (relevance
  + recency + scope, with provenance), for chats and routines alike. **Dreaming** is a
  real model-backed consolidation (dedupe + `> CONFLICT:` surfacing, bounded growth),
  run manually or automatically after 6 new user turns.
- **Scheduling**: interval or daily-at-time in any IANA timezone; exponential-backoff
  retries (3 attempts), overlap protection, and webhook-style triggers
  (`POST /api/triggers/{id}/fire`) that don't perturb the schedule. Goal progress can be
  updated manually or reported by routines (`<goal title> … NN%` in the reply, audited).

## Security model

- The HTTP API binds to `127.0.0.1` only. All `/api` routes except same-origin
  `GET /api/bootstrap` require a per-launch token (`x-openbud-token` header; SSE uses
  `?token=`). The token is also written to `<data-dir>/api-token.txt` for local tooling.
- Browser requests with a **foreign Origin are rejected (403)** — a random website
  cannot drive your local agent. Same-origin embedded UI, the Vite dev server
  (5173, proxied), and non-browser local clients (token required) are accepted.
- The **kill switch** pauses all autonomous (scheduled/triggered) work and **fails
  closed** on database errors. Manually started conversations keep working; in-flight
  turns finish (the switch gates new autonomous starts, it does not force-kill runs).
- OpenCode servers spawned by OpenBud each get their own random password; file/memory
  writes are allowlisted; Tauri ships a restrictive CSP.

## Install

Desktop installers for Windows, Linux, and macOS are attached to each
[GitHub Release](https://github.com/temidayoxyz/openbud/releases):

- **Windows**: `OpenBud_*_x64-setup.exe` (NSIS) or `.msi`
- **macOS**: `OpenBud_*.dmg` (unsigned — right-click → Open on first launch)
- **Linux**: `OpenBud_*.AppImage` or `.deb`

You also need the [OpenCode CLI](https://opencode.ai) installed and authenticated
(`opencode --version` should work). OpenBud spawns and supervises its own
`opencode serve` per workspace — you never run it manually. Prefer building from
source? See Quick start below.

## Quick start

Prerequisites: Rust (stable), Node.js + pnpm, and the OpenCode CLI installed and
authenticated (`opencode --version` should work; free models work out of the box).

```powershell
# 1. Build the frontend (embedded into the server binary)
cd web
pnpm install
pnpm build

# 2. Run the single-binary web app
cd ..
cargo run -p openbud-server
# Open http://127.0.0.1:4098
```

Configuration (environment variables):

| Variable | Default | Meaning |
|---|---|---|
| `OPENBUD_PORT` | `4098` | HTTP API/UI port |
| `OPENCODE_PORT` | `4096` | Port of the default-workspace OpenCode server (pool allocates upward) |
| `OPENBUD_DATA_DIR` | `./.openbud` | Database, memory, token file, OpenCode logs |
| `OPENCODE_BIN` | *(auto-resolved)* | Explicit path to the `opencode` executable |

### Desktop app (Tauri)

```powershell
cd src-tauri
cargo tauri dev      # development
cargo tauri build    # production bundles
```

The desktop app runs the **same server core** and deliberately uses the **same data
directory** as the web binary (`OPENBUD_DATA_DIR` or `./.openbud` relative to launch
directory) — there is only ever one database and one memory store. Closing the window
to the tray keeps background routines running; **Quit** exits cleanly and stops the
managed OpenCode servers.

### Frontend development

```powershell
cd web
pnpm dev    # Vite on http://127.0.0.1:5173, /api proxied to :4098
```

## Data locations

- Database: `<data-dir>/openbud.db` (SQLite WAL, schema v2, versioned migrations that
  preserve existing data — back up `.openbud/` before upgrading major versions).
- Memory: `<data-dir>/memory/*.md` (shared) and `<data-dir>/memory/agents/<id>/*.md`.
- API token (per launch): `<data-dir>/api-token.txt`.
- OpenCode server logs: `<data-dir>/opencode.log` / `opencode-<port>.log`.

## Development

```powershell
cargo fmt --check
cargo clippy --all-targets
cargo test            # unit + hermetic fake-OpenCode streaming integration tests
cd web; pnpm test     # ChatThread component tests (vitest + jsdom)
cd web; pnpm build    # tsc + vite production build
cargo check --manifest-path src-tauri/Cargo.toml
```

Tests never touch your real `.openbud/` data: Rust tests use temp dirs and a fake
OpenCode v2 server over loopback TCP; live acceptance tests ran against temp data dirs
with the real installed OpenCode (see `IMPLEMENTATION_CHECKLIST.md`).

## Honest limitations

- Live agent quality/latency depends entirely on your OpenCode models and config.
  Whether shell/file actions trigger approval prompts depends on your OpenCode
  permission configuration; OpenBud's pause/resume path is proven hermetically and
  engages whenever the server asks.
- No filesystem-watch triggers yet (webhook triggers + schedules cover event starts).
- No OS notifications yet; attention surfaces in-app (badges, Runs tab, Settings).
- Background autonomy requires the app process to be alive (tray mode on desktop).
  Nothing runs while the computer is off; overdue routines fire once on next launch.
