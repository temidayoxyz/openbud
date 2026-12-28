# OpenBud interface

People start with an empty workspace. Explain how OpenCode handles content and permissions, let them choose a model or continue offline, then let them create their first Bud. Show an optional first task with explicit submission language. Never seed a greeting, work history, priority, preference, or outstanding approval.

## Foundations

The source of truth is `web/src/index.css` and its Tailwind theme. Use the theme utilities for new screens.

| Token | Light | Dark | Purpose |
|---|---|---|---|
| shell | #f6f7f9 | #15171c | Navigation and background |
| surface | #ffffff | #1e2128 | Reading and editing |
| ink | #20242b | #f0f1f6 | Main copy |
| brand | #5246be | #bbb4ff | Links and icons |
| selection | #eae9fc | #343151 | Current view |
| action | #272e41 | #464077 | Solid controls and sent messages |

Use fixed indigo #5548c7 behind white primary button labels. Reserve rose for errors, amber for waiting, blue for execution and green for success. Always pair status colors with text. Honor the system theme until the user sets a local preference.

- Use Inter when present, then platform sans-serif. Body text is 14–15 px, navigation 13 px, dense metadata 11–12 px and page titles 20–24 px. The initial welcome uses 30 px. Use monospace only for technical data.
- Start with 4 px spacing increments. Prefer 12 px control gaps, 16 px group padding and 24–32 px page gutters. Use 8–12 px radii for controls and panels. Reserve 18 px and a soft shadow for the composer.
- Use Lucide icons at 16–20 px. The sprout represents the application. Bud portraits are original 64-unit SVG drawings with a consistent eye line and 12 named color swatches. Keep avatar identifiers stable. Pair swatches with a check mark, accessible name and pressed state.
- Use one primary action per setup step. Secondary choices are text or bordered controls. Destructive actions require an explicit label. Loading and offline states must retain context and editable drafts.
- At 768 px the permanent sidebar replaces the drawer. The inspector overlays chat below 1024 px and opens initially at 1200 px. Keep the reading column near 42 rem and setup near 32 rem. Test again at 375 px with the keyboard open.
- Use 150 ms transitions and respect reduced motion. Avoid motion unrelated to current state. Provide visible 2 px keyboard focus, native controls, labelled inputs, alert and status semantics and Escape dismissal. Aim for WCAG 2.2 AA and 44 px touch targets. Automated scans cannot replace keyboard and assistive technology testing.
