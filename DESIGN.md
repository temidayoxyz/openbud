# OpenBud design system

Miso, the tilted mint cat with two white eyes, anchors the wordmark and desktop icon. The first screen shows illustrations of possible Buds. The database stays empty until the user chooses Create Bud. Avoid generated greetings, work history, activity counters without events and claims about what a model can do.
Use the same mint artwork for the browser tab, wordmark, welcome and desktop icons. User portraits keep their own colors. Leave out repeated headings, internal identifiers and descriptions that restate a button. Explain consequences before actions that affect privacy or running work.

## Materials and type

Tailwind primitives and semantic states live in `web/src/index.css`. Layout, glass materials and component treatments live in `web/src/glass.css`. Keep theme variables centralized there. A fresh profile starts in dark mode. The appearance control on setup and in navigation stores the choice locally.

| Token | Light | Dark | Purpose |
|---|---|---|---|
| shell | #f0eff6 | #101014 | Navigation |
| pane | #faf9fe | #0e0e12 | Main workspace |
| surface | #ffffff | #1a191f | Editing surfaces |
| ink | #1e1c29 | #f7f6fa | Text and primary buttons |
| brand | #5742be | #c4b7ff | Links and icons |
| muted | #5c5770 | #b9b6c7 | Supporting copy |
| glass | #ffffffb8 | #222128aa | Composer, menus and inspector |
| edge | #ffffffd9 | #ffffff21 | Highlight on raised surfaces |
| selection | #e8e3ff | #ffffff13 | Current item |
| action | #272e41 | #393244 | Sent messages |

Use the bundled Geist variable font with system sans-serif fallback. Use 14–16 px for reading and controls, 12–13 px for metadata, 30 px page titles and one responsive 30–46 px question on an empty conversation. Use monospace for paths and technical output. Lucide icons typically measure 16–20 px. Use a 4 px spacing grid, 12 px between related actions, 16 px panel padding and 24–32 px gutters. Controls use 10–14 px radii. Raised panes use 16–24 px with a thin highlight. Reserve 24–36 px backdrop blur and soft depth shadows for foreground controls and modal surfaces. Fade the sky texture toward reading areas and reduce it when messages arrive.

## Interaction

- The launch experience pairs a live portrait with an explicit welcome, runtime and profile sequence. The 24 portraits and 12 swatches use stable identifiers. Preserve custom emoji. See [the artwork guide](art/README.md) for rendering and licensing.
- The centered composer moves to the bottom of an active thread. Attachments insert editable text into the draft. The user reviews it before sending. ModelPicker filters OpenCode IDs and providers, shows the selected value and explains session changes.
- Separate the personal chat status and Stop button from background work. Surface failures in Runs and use Tasks for approvals, check-ins and next scheduled work. The inspector opens on demand.
- Keep the Bud portrait and Edit action above Overview and History. Overview prioritizes goals and the next routine, with technical details collapsed. History groups results by local day, newest first, with 40 at a time. Keep search focus visible. A jump moves focus to the original message and dismisses the mobile overlay. Respect reduced motion for the highlight. Personal settings use a modal so the same controls can open from Memory.
- Setup stacks at 900 px and below. Navigation collapses below 768 px. The inspector overlays chat below 1024 px. Test 375 px screens and long names. Keep the composer near 730 px and setup forms near 440 px.
- Use 150–200 ms transitions. The idle portrait drifts 6 px over seven seconds. Disable animation under reduced motion. Pair status colors with text, label icon buttons and swatches, provide visible 2 px keyboard focus, and retain drafts on error. Native dialogs support Escape. Target WCAG AA and test keyboard access in addition to automated scans.
