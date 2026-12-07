DYNAMIC ISLAND RU 0.2.0 — WINDOWS / PySide6 + QML

FOR TESTERS — INSTALLER
The developer provides one file:
DynamicIslandRU-0.2.0-Setup.exe

1. Run the Setup.exe file.
2. Follow the Russian installation wizard.
3. Optionally select a desktop shortcut.
4. Launch Dynamic Island RU from the Start menu or desktop.
No Python installation or source files are required on the tester's computer.

The beta installer is not code-signed. Windows SmartScreen may show a reputation warning. Only run the installer if you received it from the project developer and trust its origin.

SYSTEM REQUIREMENTS
- Windows 10/11 x64
- No separately installed Python required for the packaged application.

FOR THE DEVELOPER — BUILD THE INSTALLER
1. Install CPython 3.13 x64.
2. Install Inno Setup 6 on the build computer: https://jrsoftware.org/isinfo.php
3. Run setup_and_build.bat once to create .venv and install dependencies.
4. Run build_installer.bat.
5. The resulting installer is:
   dist-installer\DynamicIslandRU-0.2.0-Setup.exe

The build script compiles the app with PyInstaller in onedir mode and then wraps the complete dist\DynamicIslandRU folder into a single Inno Setup installer. Do not send only DynamicIslandRU.exe from the dist folder.

SOURCE RUN / DEVELOPMENT
- install.bat — install Python dependencies.
- run.bat — run from source.
- build_exe.bat — build the onedir application without an installer.
- setup_and_build.bat — create the Python environment, install dependencies and build the application.
- build_installer.bat — build the application and create the single-file Windows installer.

PYTHON
The project build scripts select CPython 3.13 x64. Python 3.15 is not selected by these scripts.

DATA AND UPDATES
User data remains in %APPDATA%\DynamicIslandRU\data.json.
The installer installs the program under the current Windows user's LocalAppData\Programs folder. Uninstalling the program does not intentionally delete the user data folder. Back up important test data before testing any beta build.
For an update, run the newer Setup.exe. Install it to the same existing application folder when prompted.

DEVELOPMENT DOCUMENTATION
- PROJECT_PASSPORT.md — architecture, versioning, compatibility and handover instructions.
- CHANGELOG.md — chronological changes and verification status.

LIMITATIONS AND TESTING
- The calendar page is currently a placeholder.
- The expanded island shows system time and media elapsed/remaining time; the compact island shows only the system clock.
- The island can be switched between the main app and its own window, and assigned to a monitor.
- Windows-only integrations (WinRT media sessions, system tray, global hotkeys, fullscreen detection and GPU telemetry) require runtime testing on Windows 10/11.
- GPU telemetry currently uses NVIDIA nvidia-smi; AMD/Intel telemetry is not implemented.
- 0.2.0 source-level checks are documented in CHANGELOG.md. The installer itself, packaged runtime, upgrade and uninstall behavior must be tested on Windows before broad distribution.

This is a Beta development build.


EXPERIMENTAL RUST VERSION
A separate prototype is being developed in branch rust/wgpu-prototype.
Its source is in the rust\ directory and uses Rust + eframe/egui + WGPU + winit.
It is experimental and does not replace the Python 0.2.0 release.
See rust\README.md for build instructions and current limitations.
