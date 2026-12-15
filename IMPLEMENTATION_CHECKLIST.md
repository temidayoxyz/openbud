# OpenBud Implementation Checklist

Baseline: `0bf80ec` (pre-remediation snapshot). Data backup: `D:\Temp\openbud-phase0-backup-20261215-140652`.
Audit reference: `D:\Codebase\dsh-plugins\OPENBUD_AUDIT_REPORT.md`.

## Phase 0 — Baseline
- [x] Backup `.openbud` runtime data before any changes
- [x] `git init` + baseline commit (33 files; runtime data/build artifacts excluded)
- [x] This checklist

## Phase 1 — P0 fixes
- [x] 1A Truthful failures: remove silent fallback replies (engine + routines); errors persisted/audited/surfaced (`1644f25`)
- [x] 1B Local API security: per-launch token on mutating routes, same-origin enforcement, remove permissive CORS (`fab8b38`)
- [x] 1C Process lifecycle: explicit OpenCode shutdown on all exit paths; server stderr captured to log file (`47e3e75`)
- [x] 1D Hygiene: `cargo fmt` clean; hermetic unit test (no real OpenCode spawn); `.gitignore` additions (`74928ae`, `1644f25`)
- [x] Bonus: fixed pre-existing desktop build breaks (workspace exclude for src-tauri, missing tauri icon) (`47e3e75`)

## Phase 2 — Execution foundation
- [x] Durable `runs` + `run_events` tables (versioned migrations preserving existing data) (`588a37c`)
- [x] Streaming OpenCode v2 integration (`/api/event`, prompt_async; 60s ceiling gone) (`82df23d`)
- [x] Per-workspace OpenCode server pool; per-agent workspace resolved per run; model pinning supported
- [x] Approval interrupts wired to `permission.asked` (pause → decide → single delivery to server) (`82df23d`)
- [x] Per-agent execution serialization; cancel via flag + `/interrupt`
- [x] Boot reconciliation (stale runs interrupted, agent statuses reset, audited)
- [x] Continuous health supervision (scheduler ~60s reprobe + respawn); version surfaced in runtime status
- [x] Hermetic fake-OpenCode integration tests: permission flow + truthful failure (`27ec54c`)
- [ ] Live verification against installed OpenCode v2.5.1 (Phase 6 acceptance tests)

## Phase 3 — Memory v2
- [x] Per-agent scoped memory (+ shared user scope) (`b6cbcc2`)
- [x] Ranked/capped context injection for chat AND routines via shared `compose_prompt` (memory + active goals) (`b6cbcc2`)
- [x] Model-backed dreaming/consolidation (dedupe, `> CONFLICT:` surfacing, bounded learnings, auto after 6 new user turns) (`b6cbcc2`)
- [x] Goal context wired into prompts (progress display); goal *progress updates* land with scheduler v2 goal monitoring (Phase 4)

## Phase 4 — Autonomy
- [x] Real schedules (interval + daily-at-time with IANA timezone via chrono-tz), honest labels (`9ba8a07`)
- [x] Retry/backoff/attempt caps (60s doubling → 30m cap, 3 attempts → next slot), overlap guard, boot coalescing (overdue fires once, then schedule resumes)
- [x] Event triggers: `POST /api/triggers/{id}/fire` (schedule-preserving)
- [x] Goal progress: routine replies reporting "<goal> NN%" update + audit; `POST /api/goals/{id}/progress`
- [x] Kill switch fails closed; in-flight runs are NOT force-killed by the switch (they finish; new autonomous work is blocked) — tested semantics documented here
- [ ] OS notifications / tray badge (Phase 5 desktop pass)
- [ ] Filesystem-watch triggers (deferred: webhook + schedules cover the mandate; fs-watch is a follow-up, documented)

## Phase 5 — Frontend
- [ ] Streaming chat UI (tokens + tool activity), markdown/code rendering, stop button
- [ ] Honest loading/error/empty states; composer never loses text on failure
- [ ] SSE resync on reconnect; approval events handled; working visibility in agent list
- [ ] Inspector reachable at narrow widths; responsive layout; a11y (aria-labels, focus, contrast)
- [ ] Create-agent with prompt/workspace/model; connectors surface removed or made real (removed until real)
- [ ] Settings surface (runtime, data dir, diagnostics)

## Phase 6 — Verification
- [ ] Hermetic backend tests (fake OpenCode server): turns, approvals, scheduler, migration, recovery, security
- [ ] Live acceptance tests 1–12 against installed OpenCode
- [ ] `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test` green
- [ ] `pnpm build` (tsc + vite) green; README updated; release-readiness assessment

## Audit finding cross-reference
All 26 lettered defects (A1–A26 in mandate §2A) map to phases above; status updated per commit.
