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
