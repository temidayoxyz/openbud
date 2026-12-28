# Runtime and ownership

The web binary and the Tauri shell both start an Axum server on loopback. It owns one OpenBudEngine and one scheduler. One engine owns a given data directory at a time. The browser renders state and sends requests. Closing it does not stop the server.

## Installation and identity

A new database has no Buds, conversations, pending work, integrations or user facts. The default Markdown files contain headings. Setup explains local data and tool permissions, probes OpenCode, then asks for an identity. A user can continue offline. Only Create Bud submits a profile. A first task, if supplied, uses the same message endpoint as chat.

SQLite stores a UUID, name, role, instructions, avatar, workspace, model, activity and personal session pointer. An illustration uses a stable bud-prefixed name in the existing avatar field. Older emoji render directly. Editing the avatar leaves the session untouched. Changing context resets its pointer, never deletes messages, and does not replay old chat into a new workspace.

## Request path

1. The SPA bootstraps a per-launch token and loads snapshots. One SSE subscription carries typed events. Reconnect fetches a fresh token, current state and active event history, merged by sequence.
2. Axum checks loopback authority, origin and token. The engine writes the message, composes a prompt with identity, ranked scoped memory, active goals and the request, and creates a queued run.
3. Each Bud has separate Tokio locks for personal chat and routine execution. Turns in each group serialize. The two groups can run concurrently, as can other Buds. Each executor rereads the agent under the lock and checks cancellation. OpenCode processes are pooled per workspace with Basic auth for managed children.
4. Subscribe before submitting. Choose an explicit model or configured default, enqueue through the v2 prompt API, then filter events by session. Text deltas stream into the event log. The collector uses final text blocks for the persisted reply. A tool step alone is not completion.
5. A permission or question request creates a pending decision and a chat card. The waiting executor sends the decision to OpenCode. Cancellation, expiry and boot recovery close stale decisions. Whether a tool asks for permission comes from OpenCode configuration.
6. Completion writes messages and run state. Routines also produce review tasks and update their schedule. A lost stream or empty reply fails visibly. The recovery policy below determines what happens on restart.

## Human input

OpenCode 1.19.6 emits `question.v2.asked` with an ordered list of fields. OpenBud uses the existing waiting state and distinguishes questions by `action_kind`. The UI posts ordered arrays of labels or custom text to `POST /api/questions/{id}`. Dismissal sends `{"reject":true}`. The engine rejects wrong request types, missing fields, illegal choices and repeated decisions. One SQLite transaction updates both the pending record and the chat card. Only the waiting executor posts to the session-specific OpenCode question reply or reject endpoint. A saved answer records the user's decision. The run separately reports delivery errors and the eventual outcome. Tool results stay in Runs, including error details and bounded output.

OpenChamber's [question input parsing](https://github.com/openchamber/openchamber/blob/main/packages/ui/src/lib/opencode/questionInput.ts) and [recovery handling](https://github.com/openchamber/openchamber/blob/main/packages/ui/src/sync/recoverable-questions.ts) informed the comparison. OpenBud checks the pinned runtime's own `/doc` contract and deliberately closes orphaned requests after a server restart. It does not silently answer or replay them.

## Memory and independent work

Global and Bud-specific Markdown sections are ranked by relevance, scope and recency within a 6,000-character budget. Manual consolidation and the six-turn check use an ephemeral model session. A saved preference appearing in a later prompt demonstrates context delivery, not guaranteed model recall. Provider context compaction is delegated to OpenCode.

Every 15 seconds the scheduler checks approvals, runtime health, the pause flag and due jobs. Daily times use IANA zones. Intervals and retries advance from completion. A webhook fire leaves the calendar slot alone. A routine has its own temporary provider context and never takes the chat lock. Review actions, goals and routines remain inspectable in the SPA.

## Boundaries

MCP controls for the default or selected Bud workspace query OpenCode directly. They do not configure credentials, install servers or imply isolation. Workspace paths are working directories, not file access sandboxes. The per-launch token is not multi-user authentication. Do not expose the HTTP listener or bootstrap through a public proxy. Keep model credentials in OpenCode. Protect the whole data directory and provider data with OS permissions and backups.

## Dispatch and recovery

The transaction admitting a run also saves the full original request and workspace in `checkpoints`. Before submitting an OpenCode prompt, commit the session ID and transition the checkpoint from ready to sent. The order favors review if a crash happens between committing and sending. A missing session response allows one retry in a new session. A cancel request invalidates recovery eligibility.

On startup reconcile before accepting HTTP traffic. An unsent run with a matching workspace retains its ID and gets a newly composed prompt. An uncertain dispatch becomes interrupted. The personal session pointer is cleared if it matches that dispatch. Affected routines pause. Approval cards cannot authorize stale provider requests. The review endpoint returns the saved request only for an interrupted run. The review UI requires explicit new instructions. There is no exactly-once guarantee for external tool effects.

## Local signals

SQLite stores policy per Bud in `bud_controls`. Opt-in extraction reads direct user messages only. Separate `preferences` rows retain the accepted value and pending proposal. Up to 12 accepted values join the model prompt when enabled. The local rules are independent of model-backed Markdown consolidation. Treat the database as sensitive plaintext.

A scheduler tick converts up to three eligible follow-ups per Bud into tasks transactionally. Source IDs prevent repeated delivery. Quiet windows use an IANA zone and can cross midnight. Tauri subscribes directly to server events, filters for opted-in events outside quiet hours and sends generic native notifications. Delivery is best-effort, with durable run and task history available independently.

`file_watch` stores a relative text path and SHA-256 content fingerprint. The scheduler coalesces changes and uses the existing trigger path. Missing or unreadable files are skipped. A rejected admission restores the previous fingerprint. A crash between claiming a change and admission can miss a trigger. The file API uses a directory capability, limits listings to 500 entries and skips hidden names and links. File filters cannot identify every secret. Restrict the selected directory and OpenCode permissions.
