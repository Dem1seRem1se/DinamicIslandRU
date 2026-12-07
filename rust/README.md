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

This is an experimental scaffold. The first standalone WGSL Liquid Glass shader source is in `src/shaders/island_glass.wgsl`: rounded mask, layered tint, rim highlight, shimmer and soft glow. It is shader groundwork, not yet wired into the live island render pass. The visible island uses a layered egui/WGPU painter treatment (glow, tinted glass fill, rim and highlight). Naga validates the WGSL shader source in the test suite; the custom shader is not yet attached to a dedicated WGPU render pipeline.

Media controls, Windows media sessions, tray integration, global hotkeys, monitor selection, persisted design controls and the updater UI are still under development.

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

## Design editor

Planned controls: theme, accent color, glass opacity, glow strength, corner radius and animation intensity. Changes will be previewed live and saved separately to `%APPDATA%\\DynamicIslandRU-Rust\\settings.json`; the Python app's data file is never reused.

## In-app updater

The source repository is private, so a distributed client must not embed a GitHub personal-access token or any shared secret. The release channel must be selected before automatic downloads are enabled. The intended flow is: check a version manifest; show release notes and file size; download to staging; verify SHA-256 and publisher signature; ask a small external updater helper to replace the executable after the app exits; keep the previous binary for rollback; relaunch and confirm the new version. A versioned archive and manifest will support future sidecar assets.


## Windows startup and GitHub release checks

The Settings page can register/unregister the current executable in the current user's Windows Run key. It does not require administrator privileges.

GitHub release checks query the latest published release (including prereleases) for the configured repository. For a private repository, enter a fine-grained personal access token with read-only Contents access. The token is stored in Windows Credential Manager and is never written to the app's JSON settings. For a public repository no token is required.

The app checks for releases at startup and every six hours while running, and also offers a manual check. This milestone displays release metadata only. It does not yet download, verify, replace or install an update. Alpha/prerelease tags are not returned by the GitHub `releases/latest` endpoint.


## GitHub Releases и доступ

Репозиторий проекта публичный. Проверка опубликованных релизов и получение release assets не требуют токена. Поле PAT в настройках оставлено как резерв на случай приватного режима; секрет хранится только в Windows Credential Manager.



## Проверка сборки

Для проверки актуального состояния ветки используется GitHub Actions: `cargo check`, `cargo test` (включая проверку WGSL через Naga) и `cargo build --release` на Windows x64. Результат следует сверять с SHA текущего коммита ветки, а не только с последним завершившимся запуском.
