# Implementation and validation

## Completed

- [x] Identify the Rust repository and trace browser, API, scheduler, SQLite, Markdown files and OpenCode. Compare the baseline against OpenBot setup and actual OpenCode 1.19.6 traffic.
- [x] Remove production demo seeds and move deterministic identities into tests. Keep old user records intact.
- [x] Add welcome, connection, creation, optional first task and idle profile editing. Support 24 SVG avatars, 12 colors, custom emoji and live previews.
- [x] Correct the v2 prompt, reply, text, model and completion contracts. Add session isolation, startup checks, bounded stream handling, cancellation polling and process ownership.
- [x] Fix memory draft hydration and scope isolation, serialize file replacement, validate new schedules, guard routine admission and prevent duplicate approval decisions.
- [x] Add live default-workspace MCP controls, responsive navigation, reconnect recovery, persistent theme preference and accessible status labels.
- [x] Build the embedded Linux server and inspect the UI in Chromium. Update the setup guide, audit, architecture and design system.

## Verification record

Baseline had 24 passing Rust tests and 3 passing web tests, yet the installed CLI rejected a prompt with HTTP 400. The revised checks cover the wire payload and actual CLI in addition to the original mocked sequences.

| Check | Result |
|---|---|
| Rust format, locked Clippy with warnings denied, locked release build | Passed on Linux x86-64 |
| Rust workspace | 27 passed, including six loopback integration cases. Covers permission decisions, consolidation, scheduling, failures, retries, admission, DST, migration, profile editing and interrupted boot recovery. |
| Web | TypeScript and Vite production build passed. 6 Vitest cases passed. Main JS bundle 145.36 kB gzip. npm was used for local dependency installation without replacing the project's pnpm lockfile. |
| Release API | qa/runtime_smoke.py passed. A new install returned zero agents, tasks, routines, approvals and runs. Missing token returned 401. Foreign Origin and non-loopback Host returned 403. |
| Real OpenCode 1.19.6 with local model fixture | Passed streamed Unicode, a server restart, identical chat session ID, saved memory in model requests, a 60-second routine without a browser, and preservation of the personal session after that routine. The fixture produced deterministic text. This does not measure reasoning or real account readiness. |
| Chromium | Tested first launch, creation, first task, profile color and avatar edit, reload, memory save, primary navigation, themes, and local test MCP connect and disconnect. Inspected desktop and mobile screenshots. At 375 px there was no document overflow on the checked chat. |
| Accessibility | axe-core 4.14.1 with WCAG 2.0 and 2.1 A/AA tags reported zero violations on welcome, connection, avatar selection and all six main views in the final sampled states. Both themes were scanned for the main views. No screen-reader certification. |
| Performance | One warm local browser observation reached rendered chat in roughly 420 ms. No load or soak benchmark. |

## Open work

- [ ] Verify native Tauri packaging, tray behavior, signing, upgrades, permission prompts and OS-specific runtime discovery on each target. WebKitGTK 4.1 development libraries were unavailable here. No installers were published.
- [ ] Validate non-fixture providers, real external MCP authentication, tool-specific policies, provider compaction and long-running concurrent sessions. Preserve provider versions in release acceptance tests.
- [ ] Add a managed, integrity-checked runtime download if desired. Current onboarding detects OpenCode, links to installation instructions and rechecks availability. It does not install executables.
- [ ] Add durable, consent-aware personal follow-up extraction, quiet hours and outbound notifications. Current proactivity comes from authorized routines, triggers, goal updates and periodic memory consolidation.
- [ ] Develop safe explicit checkpoint resume for tools with side effects. Interrupted chat runs are recorded and require review. A routine can become due again. Same-Bud runs serialize, including during approvals.
- [ ] Complete independent file management, custom workspace MCP settings, event retention, broader visual regression automation, keyboard review, high-volume streaming checks and a full security review. Local authentication is unsuitable for a shared network service.
