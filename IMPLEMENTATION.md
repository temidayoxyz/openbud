# Implementation and validation

## Completed

- [x] Identify the Rust repository and trace browser, API, scheduler, SQLite, Markdown files and OpenCode. Compare the baseline against OpenBot setup and actual OpenCode 1.19.6 traffic.
- [x] Remove production demo seeds and move deterministic identities into tests. Keep old user records intact.
- [x] Add welcome, connection, creation, optional first task and idle profile editing. Support 24 illustrated avatars, 12 colors, custom emoji and live previews.
- [x] Correct the v2 prompt, reply, text, model and completion contracts. Add session isolation, startup checks, bounded stream handling, cancellation polling and process ownership.
- [x] Fix memory draft hydration and scope isolation, serialize file replacement, validate new schedules, guard routine admission and prevent duplicate approval decisions.
- [x] Add live default-workspace MCP controls, responsive navigation, reconnect recovery, persistent theme preference and accessible status labels.
- [x] Build the embedded Linux server and inspect the UI in Chromium. Update the setup guide, audit, architecture and design system.

## Verification record

Baseline had 24 passing Rust tests and 3 passing web tests, yet the installed CLI rejected a prompt with HTTP 400. The revised checks cover the wire payload and actual CLI in addition to the original mocked sequences.

| Check | Result |
|---|---|
| Rust format, locked Clippy with warnings denied, locked release build | Passed on Linux x86-64 |
| Rust workspace | 32 passed, including six loopback integration cases. Covers permission decisions, consolidation, scheduling, failures, retries, admission, DST, migration, profile editing and interrupted boot recovery. |
| Web | TypeScript and Vite production build passed. 6 Vitest cases passed. Main JS bundle 99.22 kB gzip with the Markdown renderer loaded separately (51.33 kB gzip). npm was used for local dependency installation without replacing the project's pnpm lockfile. |
| Release API | qa/runtime_smoke.py passed. A new install returned zero agents, tasks, routines, approvals and runs. Missing token returned 401. Foreign Origin and non-loopback Host returned 403. |
| Real OpenCode 1.19.6 with local model fixture | Passed streamed Unicode, a server restart, identical chat session ID, saved memory in model requests, a 60-second routine without a browser, and preservation of the personal session after that routine. The fixture produced deterministic text. This does not measure reasoning or real account readiness. |
| Chromium | Tested first launch, creation, first task, profile color and avatar edit, reload, memory save, primary navigation, themes, keyboard search, message focus, downloaded transcript contents, and local test MCP connect and disconnect. Inspected desktop and mobile screenshots. At 375 px there was no document overflow on the checked chat. |
| Accessibility | axe-core 4.14.1 with WCAG 2.0 and 2.1 A/AA tags reported zero violations on welcome, connection, avatar selection and all six main views in the final sampled states. Both themes were scanned for the main views. The rebrand passed 21 sampled states including phone and desktop history. No screen-reader certification. |
| Performance | One warm local browser observation reached rendered chat in roughly 420 ms. No load or soak benchmark. |

## Follow-up delivery

- [x] Add structured questions, permission separation, bounded tool event summaries and explicit cancellation on refusal. Test ordered answers, duplicate response rejection, permission grants and denial with real OpenCode, a loopback model and Chromium.

- [x] Install the reviewed OpenCode version with SHA-512 verification. Tested an empty Linux home and executed the installed binary.
- [x] Separate chat and background locks. Verify with concurrent requests to a real OpenCode runtime and a deterministic loopback model.
- [x] Recover unsent work and require review after dispatch. The first shutdown test exposed a race between stream failure and process exit. Setting the shutdown flag before closing child processes fixed the test.
- [x] Add opt-in preferences, conflict resolution, relative reminders, commitment and goal follow-ups, quiet hours, and desktop alerts.
- [x] Browse and preview workspace files, trigger a routine on change and select an MCP workspace. Tested a text change, one trigger after browser close, permission revocation, and a local MCP disconnect and reconnect.
- [x] Redesign onboarding, model selection, chat, composer, navigation, activity, task and memory surfaces. Ship local artwork, icons and Geist. Chromium tested empty creation, avatars, color choices, model changes, editable file insertion and a real OpenCode turn with fixture text.
- [x] Build an unsigned Debian package locally. Launched its extracted binary with Xvfb and a relocated WebKit library in the test environment. A test notification service received a generic failed-run alert and a simulated click navigated to Runs. GitHub Actions built and inspected DEB, MSI and DMG packages at 8d366e5. See the Desktop packages workflow for results on subsequent commits.

## Open verification and boundaries

- Native Windows and macOS installation, tray interactions and OS permission prompts need interactive acceptance testing. Packages are unsigned. Build checks verify payloads without publishing a release.
- Live commercial providers, external authenticated MCP accounts and long-duration load tests were outside the local fixture. No credentials are bundled.
- The local English extraction rules are intentionally narrow. The file browser is read-only. A watch observes one text file per Bud. Provider compaction and tool permission policy stay in OpenCode.
- Retention for SQLite history and cross-service exactly-once delivery remain open engineering work. Protect and back up the data directory. Never expose the server directly to a network.
