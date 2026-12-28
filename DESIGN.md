# OpenBud design system

OpenBud gives each Bud a recognizable face and a quiet place to work. When chat is empty, the portrait and a single question invite the first message. Once work begins, the conversation takes priority. Always show **which Bud is active, what it is doing and whether it needs you**.

[Identity](#identity) · [Foundations](#foundations) · [Layouts](#layouts) · [Components](#components) · [Runtime states](#runtime-states) · [Review checklist](#review-checklist)

| Dark · default | Light |
| --- | --- |
| ![Dark chat with a violet sky, centered Bud portrait and translucent composer](docs/images/chat.png) | ![Light chat with the same layout, pale sky and dark text](docs/images/light.png) |

*Screenshots show test profiles and a local test model. A fresh installation contains no Buds.*

## Identity

<img src="web/public/openbud.webp" alt="Miso, the tilted mint cat with two white eyes" width="92">

**OpenBud** is the product. **Miso** is the mint cat in the wordmark, welcome artwork, browser tab and desktop icon. **Bud** is the user’s assistant. Keep these roles distinct when a user picks Miso as their own portrait.

- Use the [master artwork](web/public/openbud.webp) at its natural aspect ratio. Keep the tilt, eye spacing, mint finish and transparent edges. Keep the product mark consistent across themes.
- Use [BudAvatar](web/src/components/BudAvatar.tsx) for user portraits. The picker has 24 silhouettes and 12 named colors. A new form starts with Pip in Iris. Only the user’s submission creates a profile.
- Store the stable identifier, such as `bud:Pip`, and the color separately. Preserve existing emoji. Keep the palette and hue mapping aligned when adding a swatch. A selected swatch needs a checkmark and an accessible name.
- Inspect artwork at sidebar size as well as welcome size. Keep faces clear of labels and focus rings. Give purely decorative artwork empty alternative text when the name is already present.

<img src="web/public/buds/Pip.webp" width="54" alt="Pip"> <img src="web/public/buds/Miso.webp" width="54" alt="Miso"> <img src="web/public/buds/Orbit.webp" width="54" alt="Orbit"> <img src="web/public/buds/Flora.webp" width="54" alt="Flora"> <img src="web/public/buds/Toast.webp" width="54" alt="Toast"> <img src="web/public/buds/Cosmo.webp" width="54" alt="Cosmo">

See the [artwork guide](art/README.md) for rendering, icon generation and font licensing.

## Foundations

[Base styles](web/src/index.css) define Tailwind tokens, focus, Markdown and semantic colors. [Glass styles](web/src/glass.css) define materials, layout and component treatments. Add new shared values there and test both themes. Dark is the first-launch default. The appearance control in setup and navigation remembers the local choice.

### Color

| CSS property | Dark | Light | Use |
| --- | --- | --- | --- |
| `--color-shell` | `#101014` | `#f0eff6` | Navigation and outer frame |
| `--pane` | `#0e0e12` | `#faf9fe` | Main reading area |
| `--color-surface` | `#1a191f` | `#ffffff` | Fields and solid surfaces |
| `--color-ink` | `#f7f6fa` | `#1e1c29` | Primary text and high-emphasis actions |
| `--muted` | `#b9b6c7` | `#5c5770` | Supporting text |
| `--color-brand` | `#c4b7ff` | `#5742be` | Interactive accents |
| `--ring` | `#b5adff` | `#6356d5` | Keyboard focus |
| `--color-action` | `#393244` | `#272e41` | Sent messages |
| `--color-selection` | `#ffffff13` | `#e8e3ff` | Selected rows |
| `--wash` | `#ffffff09` | `#ffffff9c` | Quiet tinted areas |
| `--glass` | `#222128aa` | `#ffffffb8` | Translucent foreground |
| `--line` | `#ffffff18` | `#2823471a` | Dividers |
| `--edge` | `#ffffff21` | `#ffffffd9` | Light-catching edges |
| `--sky` | `0.48` | `0.22` | Background texture opacity |

Use the semantic Tailwind families for feedback. Pair emerald with success, amber with decisions, rose with failure and blue with information. Always include a label or an explicit action. A portrait color carries no status.

### Type and rhythm

Use the bundled Geist variable font, system sans-serif fallback and `-0.012em` base tracking. Reserve monospace for paths, commands, code and technical output.

| Role | Size | Treatment |
| --- | --- | --- |
| Empty chat question | 30–46 px | One line when space permits, 1.2 line height |
| Setup heading | 28–38 px | Weight 560, 1.15 line height |
| Workspace heading | 30 px | Reduce to 26 px on small screens |
| Wordmark | 19 px | Weight 620, tight tracking |
| Composer / reply | 16 / 15 px | Reply line height 1.7, compact Markdown headings |
| Controls / metadata | 14–16 / 12–13 px | Keep instructions and decisions at reading size |

Start with a 4 px grid. Use 8 px between an icon and text, 12 px between related actions, 16 px inside a surface and 24–32 px between sections. Use 10–14 px corners on controls. Reserve pills for compact choices and circular buttons for single icons.

### Depth and motion

Keep the static sky strongest behind the welcome artwork and empty chat. Fade it behind messages. A raised surface should have a reason to sit above the page.

| Surface | Treatment |
| --- | --- |
| Reading pane | Quiet background, no shadow on each paragraph or list item |
| Composer | 730 px maximum width, 16 px padding, 23 px radius, 24 px blur and a 1 px edge |
| Bud details | 20 px radius, 32 px blur and a pane tint. Use a solid pane when overlaying chat. |
| Model and personal settings dialogs | 24 px radius, 36 px blur, inset highlight and deeper shadow |

Use `--shadow` for raised surfaces. Dark uses `0 16px 45px #0003` and light uses `0 18px 48px #34286113`. Check text against the brightest and darkest areas behind glass. Keep content readable without backdrop blur.

Use 150–200 ms feedback. Dialogs enter over 180 ms from 6 px below. Idle portraits drift 6 px over seven seconds per direction. Motion never signals a tool call by itself. With reduced motion, remove animation, transitions and smooth scrolling. Preserve focus and the destination of a history jump.

## Layouts

[Setup](web/src/components/Setup.tsx) pairs the illustration with a form up to 440 px wide. The [workspace](web/src/App.tsx) keeps navigation on the left, the selected activity in the center and optional Bud details on the right.

| Viewport | Behavior |
| --- | --- |
| 1161 px and above | Keep the inspector beside chat, up to 348 px wide. |
| 1024–1160 px | Narrow the inspector to 304 px and shorten header controls. Retain accessible names. |
| Below 1024 px | Overlay Bud details. Keep close visible and the content scrollable. |
| 900 px and below | Stack the setup illustration above the form. |
| Below 768 px | Move navigation into a drawer. Keep the active Bud and composer accessible. |
| 500 px and below | Wrap long paths and action groups. At 440 px and below, reserve space for Stop by narrowing the model label. |

The [desktop window](src-tauri/tauri.conf.json) opens at 1240 × 820 with a 900 × 640 minimum. Test phone widths in the browser. Check short heights with the keyboard open and the composer expanded.

## Components

### First launch

**Welcome → Connect → Create.** Explain workspace access and sharing before setup. Show the actual OpenCode connection state. Offer offline creation when disconnected. A discovered model can still need authentication. On the final step, preview appearance changes immediately. Use **Create Bud** for an empty chat and **Create Bud and start task** when the first task will run immediately.

### Chat and models

- [ChatThread](web/src/components/ChatThread.tsx) centers the empty composer and moves it below an active thread. Keep personal chat progress separate from background routines. Stop targets the current turn.
- Enter submits, Shift+Enter adds a line, and Enter during input method composition must leave the draft intact. Keep drafts scoped to the Bud in session storage. Preserve the draft on a send error.
- Inserting UTF-8 text up to 64 KiB puts editable content in the draft. Let the user review it before sending. The workspace browser has a separate 128 KiB read-only preview limit.
- [ModelPicker](web/src/components/ModelPicker.tsx) shows the selected model or server default. Search by provider or model ID. Keep selection, hover and keyboard focus visually distinct. Explain that switching starts a new OpenCode session and keeps OpenBud chat and memory.
- [MessageBody](web/src/components/MessageBody.tsx) handles formatted replies. Keep user messages visually distinct. Wrap long text and scroll wide code within the message.

### Bud details and history

<img align="right" src="docs/images/phone-details.png" width="165" alt="Mobile Bud details with Overview, History, goals and routines">

[Bud details](web/src/components/InspectorPane.tsx) starts with the portrait, name, role and Edit action. Keep **Overview** and **History** within reach. Put goals and routines ahead of collapsed runtime details.

[History](web/src/components/History.tsx) opens from chat with Ctrl+K or ⌘K. Search the current Bud’s loaded messages. Group by local day, newest first, in batches of 40. Selecting a result closes the mobile overlay, focuses the original message and highlights it. Export includes the entire loaded conversation regardless of the filter.

Reuse [Memory, alerts & files](web/src/components/BudControls.tsx) from Overview and Memory. Keep preference learning, follow-ups, notifications and workspace access independently opt-in. Explain what each choice enables at the point of decision.

<br clear="right">

### Background work

| Destination | User question | Prioritize |
| --- | --- | --- |
| [Tasks](web/src/components/TasksFeedView.tsx) | What needs me? | Pending decisions, reminders, routine results and upcoming work |
| [Runs](web/src/components/RunsView.tsx) | What happened? | Outcome, tool events, errors and interrupted requests |
| [Memory](web/src/components/SecondaryViews.tsx) | What does this Bud know? | Private versus shared scope, editable notes and preference conflicts |
| [Audit](web/src/components/SecondaryViews.tsx) | What changed? | Recorded actions and their timing |
| [Settings](web/src/components/SecondaryViews.tsx) | What can run? | Runtime connection, configured MCP services and automation pause |

## Runtime states

Present the state recorded by the [engine](ARCHITECTURE.md). Never populate an empty workspace with sample events, assumed progress or invented model capabilities.

| State | What the interface should communicate |
| --- | --- |
| Loading or reconnecting | Keep known content visible. Wait for a snapshot before showing an empty state. |
| Offline | Identify the unavailable service and offer the relevant connection step. Keep profile creation available. |
| Queued | A request is waiting. Avoid suggesting that a tool is already executing. |
| Running | Stream text and show observed tool activity. A completed tool step alone does not finish the run. |
| Needs input | Show the pending question or permission in Chat and Tasks. Resolve it once across both views. |
| Succeeded | Show the final reply or routine result. Keep details in Runs. |
| Failed or cancelled | Distinguish errors from deliberate stops. Offer a next step only when it is safe. |
| Interrupted | Preserve the request for review. Ask the user to check external effects before giving new instructions. |

<img src="docs/images/question.png" width="680" alt="An active question in chat with a custom time, multiple weekday choices and explicit submit and dismiss actions">

**Questions** collect information. [QuestionCard](web/src/components/QuestionCard.tsx) preserves question order and supports single choice, multiple choices and custom text where offered. Use **Send answers** and **Dismiss and stop**.

**Permissions** authorize a specific tool request. Show the requested operation before **Allow once** and **Deny and stop**. A question answer never grants tool access. A browser reload restores pending input. Ten minutes without an answer stops the turn. A server restart expires the decision and leaves interrupted work for review.

## Language and accessibility

Use sentence case and verb-led actions. Omit helper text that repeats the heading. Spend words on consequences, privacy and recovery. For example, **Allow once** names the scope of consent and **Dismiss and stop** explains what will happen to the turn.

Use Lucide icons at 16–20 px for familiar actions. Give each icon-only control an accessible name. Keep visible text on consequential actions. Use native controls and dialogs, preserve Escape and return focus to the opener. Keep a 2 px focus ring visible around controls. The composer uses its enclosing border for focus.

Target WCAG 2.2 AA. Check 4.5:1 contrast for normal text, 3:1 for large text and meaningful control boundaries, and a minimum 24 × 24 CSS px target or sufficient spacing. Aim for 44 px touch targets on phones. Verify the composited result in both themes.

## Review checklist

These are acceptance criteria for changes. Record actual results separately in [implementation and QA](IMPLEMENTATION.md).

- [ ] Start with an empty data directory. Walk through online and offline setup, then reopen an existing profile.
- [ ] Compare both themes at 375 × 812, 900 × 640 and 1240 × 820. Check the inspector on both sides of 1024 px.
- [ ] Try long names, paths, provider IDs, code blocks, empty results and a multiline draft at 200% zoom.
- [ ] Use only the keyboard to create a Bud, choose a model, search history, jump to a message and close a dialog.
- [ ] Check a question, a permission, a denial, a timeout and interrupted work. Verify that Chat, Tasks and Runs agree.
- [ ] Check reduced motion, screen reader names, focus order and contrast. Pair automated scans with manual review.
- [ ] Run the [frontend and browser checks](docs/operations.md#verification). Capture new examples only with isolated test data. Exclude credentials, real conversations and private paths.
