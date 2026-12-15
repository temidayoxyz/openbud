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
- [x] Streaming chat UI (live preview + activity notes), markdown/code rendering (react-markdown+gfm), stop button (`6d23cb9`)
- [x] Honest loading/error/empty states; composer preserves drafts on failure; load/action error banners with retry
- [x] Single SSE connection with resync-on-reconnect; approval/run events handled; working + needs-approval indicators in agent list
- [x] Inspector as overlay below lg (reachable at all widths); aria-labels, focus-visible styles, labelled controls
- [x] Create-agent with prompt/workspace/model; connectors surface REMOVED (backend was inert flags)
- [x] Settings surface (runtime URL/version, data/workspace dirs, kill switch, re-probe)
- [x] Desktop: unified data dir with web app (no split-brain), Tauri CSP set (`97ded83`)
- [ ] OS notifications / tray badge (follow-up; tray Show/Quit + clean shutdown work)

## Phase 6 — Verification
- [x] Hermetic backend tests (fake OpenCode v2 server): streaming permission flow, truthful failure, dreaming, scheduler backoff/overlap/trigger/goal-scan, migration v1→v2, boot reconciliation, origin policy (22 Rust tests)
- [x] Live acceptance tests vs installed OpenCode v2.5.1 (temp data dirs; real `.openbud` untouched — verified byte-identical counts/sizes):
  - T1 persistent conversation ✓ · T2 memory consolidate+retain ✓ · T3 independent routine artifact ✓
  - T4 long turn ✓ (14s live; no 60s ceiling by design — async prompt + event collect, 2h cap)
  - T5 approval: live server auto-allowed shell (asked=false); pause→decide→deliver→resume proven hermetically
  - T6 daily schedule fired on time (14:09 UTC) and advanced ✓ · T7 mid-run kill → reboot reconciled to `interrupted` ✓
  - T8 opencode killed → next turn respawned and succeeded ✓ · T9 kill switch blocked trigger live ✓
  - T10 memory isolation ✓ + workspace file isolation ✓ · T11 composer-preservation component tests (3) + resync-on-reconnect code ✓
  - T12 web live-verified; desktop compiles (`cargo check`), same server core + unified data dir; GUI launch not performed (documented)
- [x] `cargo fmt --check`, `cargo clippy --all-targets` (0 warnings), `cargo test` (22), `pnpm test` (3), `pnpm build`, Tauri check — all green
- [x] README rewritten; `docs/DECISIONS.md` (ADRs); release-readiness assessment in final report
- [x] Live testing found and fixed 4 product bugs: Windows `.cmd` spawn resolution, server password auth (401), v2 `{data}` envelope, dead-child respawn supervision

## Audit finding cross-reference
All 26 lettered defects (A1–A26 in mandate §2A) map to phases above; status updated per commit.
