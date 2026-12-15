# OVERLORD — integration audit and design handoff

Date: 2026-12-15
Target baseline: `rust/wgpu-prototype`, commit `f99d2cc`
Application package version: `0.8.0`
Design target: `0.8.1-design` (design work only; no application version change)

## Findings confirmed on the Windows workstation

- The checked-out root project is on `rust/wgpu-prototype`, tracking `origin/rust/wgpu-prototype`.
- At audit time, `git status --porcelain` returned no changes.
- The root project contains `rust/Cargo.toml` and `rust/src/main.rs`.
- Main UI: eframe/egui 0.38 with the WGPU backend.
- Floating island: a separate native Win32 window using Direct2D / DirectComposition / DirectWrite; it is not rendered by the main egui WGPU surface.
- Main UI logic is concentrated in `rust/src/main.rs` (approximately 6,186 lines / 338 KB).
- Existing sidebar navigation includes Home, Notifications, Tasks, Notes, Focus, Music, Calendar, System, Automation, Feedback, Island Builder and Settings. Sidebar uses a vertical ScrollArea.
- Existing app styling is explicitly Dark-only in `apply_app_style`: it calls `ctx.set_theme(egui::Theme::Dark)`, sets dark visuals and hardcodes dark surface/text colors.
- Existing accent is stored in `DesignSettings.accent`; presets include System Blue, Emerald, Violet and Graphite. OVERLORD design target uses Violet as the default accent.
- The app already has reusable visual helpers such as `glass_card`, `glass_panel`, `nav_item`, `glass_button`, `glass_text` and `glass_progress`.
- Existing page renderers are separate methods (for example `show_home`, `show_tasks`, `show_notes`, `show_focus`, `show_music`, `show_calendar`, `show_system`, `show_island_builder`, `show_settings`), but many still contain literal colors. Changing only egui Visuals will not create a complete light theme.
- A second older test copy exists at `Тест/DinamicIslandRU-rust-wgpu-prototype`; it reports package version 0.2.12 and is not the selected implementation base.

## Build verification limitation

The current workstation session did not expose `cargo` or `rustc` in PATH, and neither executable was found under the standard per-user `.cargo/bin` location. No Rust build or test was run. Do not treat this audit as a passing build. Before source refactoring, restore the Rust toolchain or identify the project's configured toolchain location.

## Design token source

The JSON file `design/overlord.tokens.json` captures the actual colors sampled from:
- `OVERLORD_Figma_Assets/01_Экраны/19_App_Shell_Dark.svg`
- `OVERLORD_Figma_Assets/01_Экраны/20_App_Shell_Light.svg`

Spacing, radius, typography and motion values follow the approved OVERLORD foundation sheets. A few semantic roles (sidebar light, success light, island surface) are implementation aliases and should be visually reviewed against the final Figma board.

## Safe implementation plan

1. Restore and verify Rust toolchain; run baseline `cargo test` before editing.
2. Extract a typed `ThemeMode` and `AppPalette` into a small design module. Preserve serde defaults so old settings.json files migrate safely.
3. Add a persisted Light / Dark / System preference without changing island glass appearance settings or the user's accent selection.
4. Refactor shared shell components first: root background, sidebar, navigation items, top bar, panels, inputs and buttons.
5. Replace page-level hardcoded colors incrementally. Do not claim full Light mode until every page, dialog, toast and popup is theme-aware.
6. Keep the native island palette independent initially; synchronize accent and theme only after the app palette is stable.
7. Run tests after each coherent code block; then run one consolidated CI build and a single manual Windows test pass.

## Explicit non-actions

- No Rust source files were changed in this audit.
- No branch, commit, tag, release or pull request was created.
- No application version was changed.
- No Figma file was modified.
