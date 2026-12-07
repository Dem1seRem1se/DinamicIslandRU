# Dynamic Island RU — Rust / WGPU prototype

**Branch:** `rust/wgpu-prototype`  
**Prototype version:** `0.1.0-alpha.1`  
**Status:** initial UI scaffold; not a replacement for Python 0.2.0.

## Technology

- Rust 2024
- `eframe 0.38` as the native application shell
- `egui 0.38` for UI
- `egui-wgpu / wgpu 30` for GPU rendering
- `winit 0.30` through eframe for native windows and input
- `chrono` for local system time

The WGPU renderer is selected explicitly. eframe is used as the integration layer so we can build the application UI and native windows without first maintaining a custom event loop and egui renderer. It still uses WGPU; it is not the OpenGL/Glow backend.

## Current prototype

- Russian-language application shell with navigation for the eight planned sections.
- Dark visual theme and an initial island preview.
- Separate floating island viewport with always-on-top and transparent-window hints.
- Return-to-application control; the main window is hidden while the island is active.
- System clock in the app and floating island.

This is only the first scaffold. Media controls, Windows media sessions, tray integration, global hotkeys, monitor selection, settings migration, and custom WGSL effects are not implemented yet.

## Build on Windows

1. Install the stable Rust toolchain using https://rustup.rs/.
2. Open a terminal in this directory.
3. Run `run.bat` for a debug launch, or `build.bat` for a check and release build.

The first Cargo build downloads dependencies from crates.io. The resulting executable is `target\\release\\dynamic-island-ru.exe`.

## Data safety

The Rust prototype must not overwrite the Python app's `%APPDATA%\\DynamicIslandRU\\data.json`. Its own settings path will be introduced separately (planned: `%APPDATA%\\DynamicIslandRU-Rust\\data.json`). Import from the Python app will be an explicit, one-way migration step after the Rust settings schema is defined.

## Next milestones

1. Confirm the WGPU window and floating viewport run correctly on Windows 10/11.
2. Build the island's own WGPU shader layer (rounded glass, soft glow, subtle gradients and transitions).
3. Add monitor enumeration and refresh-rate-aware animation scheduling.
4. Add Windows media-session support and track elapsed/remaining time.
5. Add tray, app/island visibility state machine, settings and data migration.
6. Port the remaining application pages and prepare a standalone Windows release.

## Verification

No Windows build or GUI runtime test has been performed by this initial commit. Do not treat source creation or GitHub upload as proof that the prototype compiles or runs.
