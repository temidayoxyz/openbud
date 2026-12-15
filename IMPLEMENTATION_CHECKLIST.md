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
- [ ] Durable `runs` + `run_events` tables (versioned migrations preserving existing data)
- [ ] Streaming OpenCode integration (event subscription → SSE to UI; remove 60s ceiling)
- [ ] Per-workspace OpenCode server pool; per-agent workspace/model honored
- [ ] Approval interrupts wired to OpenCode permission events (pause/resume/reject real)
- [ ] Per-agent execution serialization; abort/cancel support
- [ ] Boot reconciliation (stale working/running states)
- [ ] Continuous health supervision + respawn; truthful runtime status

## Phase 3 — Memory v2
- [ ] Per-agent scoped memory (+ shared user scope)
- [ ] Ranked/capped context injection for chat AND routines (goals + recent activity included)
- [ ] Model-backed dreaming/consolidation (dedupe, conflict surfacing, bounded growth)
- [ ] Goal progress update path (agent-proposed, recorded)

## Phase 4 — Autonomy
- [ ] Real schedules (interval + daily-at-time with timezone), honest labels computed from schedule
- [ ] Retry/backoff/attempt caps, overlap policy, boot catch-up policy
- [ ] Event triggers (webhook endpoint at minimum)
- [ ] Notifications (in-app attention feed; Tauri tray badge)
- [ ] Kill switch fails closed; defined semantics for in-flight runs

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
