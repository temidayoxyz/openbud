# Runtime and ownership

The web binary and the Tauri shell both start an Axum server on loopback. It owns one OpenBudEngine and one scheduler. One engine owns a given data directory at a time. The browser renders state and sends requests. Closing it does not stop the server.

## Installation and identity

A new database has no Buds, conversations, pending work, integrations or user facts. The default Markdown files contain headings. Setup explains local data and tool permissions, probes OpenCode, then asks for an identity. A user can continue offline. Only Create Bud submits a profile. A first task, if supplied, uses the same message endpoint as chat.

SQLite stores a UUID, name, role, instructions, avatar, workspace, model, activity and personal session pointer. An illustration uses a stable bud-prefixed name in the existing avatar field. Older emoji render directly. Editing the avatar leaves the session untouched. Changing context resets its pointer, never deletes messages, and does not replay old chat into a new workspace.

## Request path

1. The SPA bootstraps a per-launch token and loads snapshots. One SSE subscription carries typed events. Reconnect fetches a fresh token, current state and active event history, merged by sequence.
2. Axum checks loopback authority, origin and token. The engine writes the message, composes a prompt with identity, ranked scoped memory, active goals and the request, and creates a queued run.
3. Tokio serializes work per Bud. Other Buds may work concurrently. Each executor rereads the agent under the lock and checks cancellation. OpenCode processes are pooled per workspace with Basic auth for managed children.
4. Subscribe before submitting. Choose an explicit model or configured default, enqueue through the v2 prompt API, then filter events by session. Text deltas stream into the event log. The collector uses final text blocks for the persisted reply. A tool step alone is not completion.
5. A permission request creates a pending decision and a chat card. The waiting executor sends the decision to OpenCode. Cancellation, expiry and boot recovery close stale decisions. Whether a tool asks for permission comes from OpenCode configuration.
6. Completion writes messages and run state. Routines also produce review tasks and update their schedule. A lost stream or empty reply fails visibly. Shutdown interrupts unfinished work on next boot. No arbitrary replay of an interrupted chat is attempted.

## Memory and independent work

Global and Bud-specific Markdown sections are ranked by relevance, scope and recency within a 6,000-character budget. Manual consolidation and the six-turn check use an ephemeral model session. A saved preference appearing in a later prompt demonstrates context delivery, not guaranteed model recall. Provider context compaction is delegated to OpenCode.

Every 15 seconds the scheduler checks approvals, runtime health, the pause flag and due jobs. Daily times use IANA zones. Intervals and retries advance from completion. A webhook fire leaves the calendar slot alone. A routine has its own temporary provider context but shares the Bud execution lock. Review actions, goals and routines remain inspectable in the SPA.

## Boundaries

The default workspace MCP controls query OpenCode directly. They do not configure credentials, install servers or imply isolation. Workspace paths are working directories, not file access sandboxes. The per-launch token is not multi-user authentication. Do not expose the HTTP listener or bootstrap through a public proxy. Keep model credentials in OpenCode. Protect the whole data directory and provider data with OS permissions and backups.
