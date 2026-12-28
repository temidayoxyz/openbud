# OpenBud audit

Baseline `temidayoxyz/openbud` at `ddad2b7`. Scope includes the Rust engine, SQLite and Markdown stores, Axum and SSE, React, packaging and the desktop lifecycle. This is a source review and local acceptance exercise, not a security certification. The earlier checklist describes a different revision.

## Critical

| Finding | Evidence and effect | Resolution |
|---|---|---|
| The shipped adapter could not start a turn on OpenCode 1.19.6 | A real session accepted creation but rejected the top-level text field with HTTP 400. The fake accepted any JSON. The successful trace ended at session.next.step.ended with finish stop. The original collector waited for a different event. | Send prompt.text, parse textID and session.next events, distinguish stop from tool steps, send permission decisions as reply. Updated contract tests and exercised the real CLI with a loopback model. |
| New installs could act without a user-created Bud | Database startup inserted four agents, three enabled timers, invented progress, an approval and sample preferences. | Removed production seeds. Four named test identities now exist only in test fixtures. Initial setup creates nothing until submission. Existing rows are preserved. Inspect and disable any old demo schedules before running a migrated database. |

## High

| Finding | Root cause and action |
|---|---|
| Missing interactive input | A real question tool call left the run running without a form. Route question events into durable cards, validate ordered answers and send them through the originating session. |
| Rejection stalled the chat queue | The runtime sent a failed tool event without a terminal step on dismissal and denial. Explicitly end those turns after delivering the rejection. |
| Missing session retry | Wrapping the prompt error in formatted text erased its typed 404 cause. Preserve the cause so only a missing saved session gets a fresh session. |
| Session crossover | Queued work read the Bud before waiting. Read after the lock. Reject events without a matching session ID. Routine executions use separate sessions and leave the personal conversation pointer intact. |
| Duplicate side effects | A general prompt error caused a second submission. Only retry a missing saved session on HTTP 404. Routine admission now uses one conditional INSERT. Approval decisions update pending records only. Failed routines can still retry, so design side effects to be idempotent. |
| Stream and cancellation | The 60-second client deadline applied to long SSE streams. Use a separate stream deadline, wake idle receivers to check cancellation, buffer bytes through line boundaries and stop readers when receivers close. |
| Disconnected runtime | HTML responses could pass health checks. A cold catalogue first returned zero models. An admitted prompt without a model could stall. Require JSON health and version, wait for provider discovery, validate pinned models and interrupt turns with no execution step after two minutes. |
| State after restart | The browser kept the preceding API token. Rebootstrap and reconcile SSE on reconnect and lag. Claim the data folder with a file lock before boot recovery. Expire orphaned live approvals. |
| Memory editor | An empty initial draft compared unequal to existing content, blocking hydration and risking overwrite. Use the saved file until edited and key changes by Bud, scope and filename. Serialize file replacement and consolidation writes. |
| Local access | Reject non-loopback Host even without Origin. Only expose model identifiers and MCP state, never provider request headers. The localhost bootstrap remains available to local processes. Use a trusted OS account. |

## Medium

- Daily schedules checked too few days near a DST gap. Reject malformed new schedules and check the following day. The scheduler still requires a running host.
- The permanent sidebar and open inspector displaced chat on a phone. Navigation now collapses. Drafts and profile forms are isolated per Bud. Screen reader labels and contrast were checked in Chromium.
- Connector flags in SQLite did not operate MCP. Settings now reads and changes actual configured servers on the default OpenCode workspace. The legacy connector API remains for compatibility.
- No user-facing configuration after creation. Profile edits now preserve the Bud ID, messages and files. Identity or workspace changes deliberately start a new provider context. Busy profiles reject edits.
- Desktop close and data location differed from the original README. Added a close-to-tray handler, platform data directory fallback and shutdown of pooled clients. Native platform validation remains open.

## Low

Removed an unused manifest dependency, corrected stale lockfile package versions, replaced misleading placeholders, aligned terminology and centralized theme colors. The generated TypeScript build-info file should eventually be untracked.

## Reference material and limits

- [OpenCode server API](https://opencode.ai/docs/server/) plus the version-matched `@opencode-ai/sdk@1.19.6` declarations and observed SSE frames. Published and installed API versions differ. Test upgrades against the actual CLI.
- [OpenBot at 984520a1](https://github.com/openbot-hub/openbot/tree/984520a1) including README agent setup, FirstRunFlow, SetupProviderPicker, agent-welcome and docs/architecture/agents.md. OpenBot separates runtime connection, creation, first work and follow-ups. OpenBud keeps OpenCode and uses an explicit optional first task. No generated welcome is presented as user input.
- [OpenAI scheduled tasks](https://help.openai.com/en/articles/10291617-scheduled-tasks-in-chatgpt) informed the distinction between a persistent service and a conversation. A specific public Dots implementation was not verified. No claims about private Dots, Muse or GrokBot internals are made.

Remaining risks include incomplete atomicity across run, message and external tool writes, possible side effects during interruption, unbounded SQLite history, trusted local processes, and incomplete validation of platform installers, external providers and tool permissions.

## Follow-up audit

| Severity | Finding and cause | Change and verification |
|---|---|---|
| High | A shared lock held up chat behind routines even though their provider sessions differed. | Serialize chat and background work separately. A real OpenCode session answered while the routine fixture was deliberately blocked. |
| High | A preview could not reconstruct a queued request. Terminating the provider on exit could also surface as a normal failure before reconciliation. | Store request, workspace and dispatch boundary transactionally. Signal shutdown before stopping children. Restart testing stopped a dispatched chat with another queued and verified review versus one recovered turn. |
| High | Installing an arbitrary binary or exposing an unrestricted file reader would add unnecessary authority. | Require a pinned archive digest, fixed extraction target, explicit download and per-Bud read permission. Bound and filter capability-relative file reads. Disable browsing on workspace change. |
| Medium | Personal preferences, commitments and goal reminders relied on manual notes and scheduled prompts. | Added opt-in local rules, durable conflict review, pending reminders, quiet windows and task delivery. Tested restart, delayed delivery and duplicate suppression. |
| Medium | Desktop activity relied on the user reopening the app. The default MCP view missed tools in other workspaces. | Subscribe from Tauri and route clicks to the app. Query each selected workspace. Tested notification dispatch and click with a Linux D-Bus fixture and local MCP reconnect in Chromium. |
| Medium | The main experience retained three competing columns. Model selection was hidden in a form. Empty task buckets implied activity with no data. | Collapsed details by default, centered the new composer, introduced a searchable model menu, and derived live task groups from actual records. Tested the rendered onboarding and chat at 375 and 1380 px. |
| Low | The new light sidebar label initially failed contrast. | Darkened the label and reran axe-core. |

The workspace watch coalesces changes and is unsuitable for guaranteed event delivery. File previews do not restrict OpenCode tool access. Learned preferences and checkpoint text are local plaintext. Real provider authorization, signing and OS permission prompts require separate release validation.
