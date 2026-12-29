# Changelog

All notable changes to OpenBud are documented here, following
[Keep a Changelog](https://keepachangelog.com/) and
[Semantic Versioning](https://semver.org/).

## [2.0.2](docs/releases/v2.0.2.md)

- Restore the existing desktop window when OpenBud is launched again.
- Select a free OpenCode port when 4096 is busy and allow more time for slow startup.
- Supervise the native Windows OpenCode process when available so it exits with OpenBud.

## [2.0.1](docs/releases/v2.0.1.md)

- Fix HTTP 400 on prompt submission with OpenCode 2.6.7 while retaining support for 1.19.6. OpenBud switches formats only when OpenCode explicitly rejects a missing prompt field.
- Support OpenCode 2.6.7 question forms, permission decisions and tool activity, including command exit codes.

## [2.0.0](docs/releases/v2.0.0.md)

- Start with an empty workspace and create the first Bud during onboarding. Existing profiles and schedules are preserved.
- Choose from 24 portraits and 12 colors, switch models, search chat history and export conversations.
- Answer OpenCode questions in chat and approve individual tool calls.
- Run routines independently of chat, recover queued work and review interrupted requests.
- Enable preference learning, reminders, file triggers and desktop alerts per Bud.

## [1.0.0] - 2026-12-15

First stable release. Since the audit-era prototype, OpenBud has been rebuilt around a
durable, truthful execution core (see `docs/DECISIONS.md` for the architecture record).

### Added

- **Durable runs** — chat turns and routine executions as persisted, inspectable runs
  with full event trails, per-agent serialization, cancellation, and boot reconciliation
- **Streaming OpenCode v2 integration** — async prompts over the event stream, live
  tool/step visibility, per-workspace server pool with supervised spawn/respawn,
  per-agent model pinning
- **Real approval interrupts** — permission requests pause execution; decisions are
  delivered to OpenCode exactly once (10-minute expiry auto-rejects)
- **Memory v2** — per-agent scoped + shared user memory, ranked/bounded context
  injection for chat and routines, active goals in every prompt, and model-backed
  dreaming (manual + automatic after 6 new user turns) with conflict surfacing
- **Scheduler v2** — interval and daily-at-time schedules in IANA timezones,
  exponential-backoff retries, overlap protection, webhook triggers
  (`POST /api/triggers/{id}/fire`), goal-progress reporting from routine replies
- **UI** — live streaming chat with Markdown, Runs and Settings views, scoped Memory
  editor, schedule-aware routine forms, honest loading/error states
- **Desktop** — Tauri tray app sharing the web app's server core and data directory

### Fixed

- Silent fallback replies that masqueraded as agent responses — failures are now
  recorded, audited, and surfaced truthfully
- Blocking 60-second prompt ceiling removed (streaming turns; 2-hour safety cap)
- Windows `opencode` spawn resolution (npm `.cmd` shims), v2 `{data}` envelope handling,
  dead-server respawn supervision
- Orphaned OpenCode processes on exit; agents stuck in `working` after crashes
- Lost SSE events (single resyncing connection with refetch on reconnect)
- Misleading schedule labels — labels are now generated from the actual schedule

### Security

- Authenticated local API (per-launch token, same-origin enforcement); permissive CORS removed
- Kill switch fails closed on database errors
- Per-server OpenCode passwords; restrictive Tauri CSP

### Removed

- inert Connectors surface (flags without implementations; will return when real)

[1.0.0]: https://github.com/temidayoxyz/openbud/releases/tag/v1.0.0
