# OVERLORD — Rust/wgpu Implementation Backlog
This is the proposed build order. It does not claim that any code has been changed.

## Phase 0 — Baseline and integration audit
- [ ] Inspect current Rust/wgpu branch and identify current entry points.
- [ ] Map existing modules to the design handoff.
- [ ] Confirm current windowing, rendering, input and persistence crates.
- [ ] Record build command and existing warnings before changes.

## Phase 1 — Design foundation
- [ ] Add semantic light/dark theme tokens.
- [ ] Add spacing, typography and radius scales.
- [ ] Build reusable button, input, card, badge, toggle, slider and menu components.
- [ ] Add focus, hover, pressed, disabled and keyboard states.
- [ ] Verify both themes before building page layouts.

## Phase 2 — App shell
- [ ] Implement sidebar with all eight destinations.
- [ ] Wire navigation to actual page content.
- [ ] Add independent sidebar/content scrolling.
- [ ] Implement compact sidebar behavior and minimum window constraints.
- [ ] Add top bar, status region and quick actions.

## Phase 3 — Productivity pages
- [ ] Tasks: create, edit, complete, prioritize, persist.
- [ ] Notes: list, editor, tags, autosave status, persist.
- [ ] Calendar: month navigation, agenda and event details.
- [ ] Focus: monotonic countdown, pause/resume/reset and configurable intervals.

## Phase 4 — Media
- [ ] Connect Windows media sessions.
- [ ] Resolve active session and source priority.
- [ ] Display actual artwork and metadata; handle absent artwork.
- [ ] Implement transport controls and queue.
- [ ] Keep compact island free of seek slider.
- [ ] Keep output selection and volume in expanded controls.

## Phase 5 — Dynamic Island
- [ ] Implement separate transparent island window.
- [ ] Implement compact/expanded state machine.
- [ ] Wire time, media, focus and notification content.
- [ ] Implement app/island mutually exclusive navigation.
- [ ] Implement motion with time-based transitions.

## Phase 6 — Multi-monitor and rendering
- [ ] Enumerate displays, DPI, work areas and refresh rates.
- [ ] Persist monitor identity and relative island anchor.
- [ ] Handle mixed DPI, negative coordinates and hot-plug.
- [ ] Adapt presentation to target monitor refresh rate.
- [ ] Suppress island over fullscreen/borderless apps and restore safely.

## Phase 7 — Verification
- [ ] Run one consolidated CI build after implementation block is complete.
- [ ] Perform one consolidated manual test pass.
- [ ] Test 100/125/150% scaling and mixed refresh displays.
- [ ] Test app/island transitions, persistence, media and fullscreen behavior.
- [ ] Fix critical regressions before considering a release.

## Latest local implementation note — 2026-12-15
- [x] Add a shared responsive column-count helper for workspace layouts.
- [x] Adapt the home dashboard metrics to 1–4 columns.
- [x] Adapt task and system metric cards to narrow widths.
- [x] Stack paired summary cards on notifications, notes, focus, calendar, system and settings pages when needed.
- [x] Stack the task creation input and action button on narrow content areas.
- [x] Scale and truncate shared page headings to prevent overflow.
- [x] Add distinct hover and pressed states to shared circular controls and sidebar navigation.
- [x] Add tooltips to navigation entries for discoverability.
- [x] Adapt the top bar title, date/time and margins to narrow windows.
- [x] Stack the weather city input and action button on narrow settings cards.
- [x] Introduce a shared animated OVERLORD switch for application and notification behavior settings.
- [x] Replace default checkboxes with the custom switch in Do Not Disturb, Windows notification cleanup and autostart settings.
- [x] Expand island design sliders to the available card width for consistent control alignment.
- [x] Reuse the animated OVERLORD switch for automation-rule enablement and per-app notification cards.
- [x] Replace island widget visibility/title/detail checkboxes with aligned switch rows.
- [x] Expand notification-card duration and focus-duration sliders to full content width.
- [x] Keep task-completion checkboxes as checkboxes because they represent discrete checklist completion, not a persistent feature toggle.
- [x] Give the notes editor a full-width, consistent writing surface.
- [x] Adapt notification history search to narrow content widths.
- [x] Normalize calendar date, time, title and details fields to consistent heights and responsive stacking.
- [x] Make profile naming actions wrap cleanly and give JSON import a larger editing surface.
- [x] Normalize the GitHub token field and allow the media-session selector row to wrap.
- [x] Make focus timer actions and notes save controls wrap on narrow screens.
- [x] Make full-mode music transport controls distribute evenly inside each card's actual width.
- [x] Make full-mode focus actions calculate equal button widths from the available card space.
- [x] Rebalance compact and full island clock lanes to avoid crowding navigation and window-control hit areas.
- [x] Size music transport controls and their hit areas to the available card width, including narrow cards.
- [x] Size focus action buttons to the available card width and use compact glyph labels when space is limited.
- [x] Add restrained per-widget surface shadows while preserving the glass transparency and keeping small controls shadow-free.
- [x] Make compact-expanded and full-mode tab widths responsive to the number of enabled tabs, reserving room for the add-tab action.
- [x] Increase full widget-card height and adjust focus status/actions to prevent text/button overlap and keep controls inside the card.
- [x] Distribute fractional card-width remainder to the final card so the widget row fills its available width without cumulative gaps.
- [x] Tighten the weighted-card layout test to verify the row fills the exact available width.
- [x] Connect the island transition duration to the animation-intensity setting, with bounded timing and safe fallback for invalid values.
- [x] Add unit coverage for transition-duration scaling at minimum, maximum, intermediate and invalid intensity values.
- [ ] Compile and visually verify the current local changes (Rust toolchain is not available in the connected Windows environment yet).
- Note: changes are local and uncommitted on `design/overlord-integration`.
