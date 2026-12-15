# Architecture Decision Records (concise)

Context: remediation of the audited prototype (see `IMPLEMENTATION_CHECKLIST.md` for the
finding-by-finding record). Each entry: decision → why → consequence.

## ADR-1: Durable runs are the unit of work

Chat turns and routine executions are the same persisted object (`runs` +
`run_events`) with an explicit lifecycle. *Why:* the prototype had request/response
turns and a polling loop; nothing survived restarts coherently and failures were
invisible. *Consequence:* boot reconciliation can mark interrupted work truthfully;
the UI shows one history for everything; scheduling advances on run completion.

## ADR-2: Streaming OpenCode v2 integration; no blocking prompt, no fallback

`prompt_async` + `/api/event` consumption replaces the blocking
`POST /session/{id}/message` (60s ceiling). Any failure surfaces as a failed run +
system error card + audit — never a fabricated reply. *Why:* the silent fallback was
the product's central lie (audit P0). *Consequence:* turns can run for hours (2h safety
ceiling), progress/tool activity is visible live, empty completions are failures.

## ADR-3: Approvals pause execution; single delivery point

`permission.asked` creates an approval row + chat card and parks the executor in a
poll loop; the executor (only) delivers the decision to OpenCode. Expiry (10m)
auto-rejects through the same path. *Why:* delivering from both the HTTP handler and
the executor risks double-replies; delivering from neither (prototype) faked consent.
*Consequence:* "Allow" means the agent actually resumes; denial actually skips.

## ADR-4: Per-workspace OpenCode server pool with supervised lifecycle

One server per workspace directory, spawned with a per-client
`OPENCODE_SERVER_PASSWORD` (Basic auth on all calls), binary resolved across
PATH shims/`%APPDATA%\npm`/`~/.opencode/bin`/`OPENCODE_BIN`, stderr captured to
`<data-dir>/opencode-<port>.log`, dead children reaped and respawned (two-cycle
kill-and-respawn), explicit `shutdown()` on every exit path. *Why:* live testing proved
bare-name spawn fails on Windows npm installs and crashed servers were never replaced.
*Consequence:* agents in different folders never share a server; OpenCode death
recovers automatically within a turn or a 15s reprobe.

## ADR-5: Scoped, ranked, bounded memory; model-backed dreaming

Memory files split into shared user scope and per-agent scope. Prompt context is
section-ranked (query relevance, scope, recency) with provenance and a hard char
budget, shared by chat and routines. Dreaming is an ephemeral OpenCode session that
consolidates transcripts into `learnings.md` (dedupe, `> CONFLICT:` lines, size-capped
with oldest-section trimming), triggered manually or after 6 new user turns.
*Why:* verbatim whole-file dumps were unbounded, relevance-blind, and routines got no
context at all. *Consequence:* memory demonstrably changes behavior (verified live:
consolidated fact appears in agent scope only; a fresh agent correctly disclaims it).

## ADR-6: Local API security = same-origin guard + per-launch token

Foreign-Origin browser requests get 403; everything except same-origin
`/api/bootstrap` requires the per-launch token (header, or `?token=` for SSE).
*Why:* permissive CORS + no auth let any website drive a shell-capable local agent.
*Consequence:* embedded UI/Tauri/dev-proxy flows work unchanged; arbitrary sites and
token-less clients cannot reach the API. Trade-off accepted: any local process running
as the user can read the token file — same trust boundary as the files themselves.

## ADR-7: One data home for web and desktop

Tauri uses `OPENBUD_DATA_DIR` or `./.openbud` exactly like the web binary.
*Why:* app-data-dir forking created two divergent databases/memories (audit T12).
*Consequence:* predictable upgrades; document the path before major migrations.

## ADR-8: Kill switch fails closed; gates starts, not in-flight work

DB errors reading the switch now mean "paused". The switch blocks new autonomous
(scheduled/triggered) runs; manual conversations continue; in-flight turns finish
their current turn. *Why:* fail-open on corruption is the wrong default for an
autonomous agent; force-killing mid-turn corrupts the truthful-run model.
*Consequence:* semantics are documented in-app (Settings) and covered by tests.
