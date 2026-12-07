DYNAMIC ISLAND RU 0.1.0 BETA FIXED 11 — WINDOWS / PySide6 + QML

REQUIREMENTS
- Windows 10/11 x64
- CPython 3.13 x64
- Internet access for the first dependency installation

INSTALL AND RUN
1. Extract the complete project folder to a writable location.
2. Run setup_and_build.bat for automatic environment setup, dependency installation and EXE compilation.
3. To run from source instead, run install.bat once and then run.bat.

BUILD OUTPUT
- Executable: dist\DynamicIslandRU\DynamicIslandRU.exe
- PyInstaller uses onedir mode. Distribute the complete dist\DynamicIslandRU folder, not only the EXE.
- Build and runtime verification must be performed on Windows.

PYTHON
The project setup scripts explicitly select CPython 3.13 x64. Python 3.15 is not selected by these scripts.

NAVIGATION
The main window contains eight independent pages: Главная, Задачи, Заметки, Фокус, Музыка, Календарь, Система and Настройки.
Pages are switched directly through StackLayout. Click a page in the left menu; the selected page is controlled by backend.page. The Settings page has its own vertical scroll area.
The work-session and focus timers are shown on the Главная page; the Фокус page has its own focus timer. The app forces the Qt Quick Controls "Basic" style so the dark custom design is applied.

ISLAND
The island expands on mouse hover (can be disabled in Settings). The + button pins it open. Settings contain options for track title, timer, CPU/RAM/GPU metrics and dynamic colours based on the island background.

DATA
User data remains in %APPDATA%\DynamicIslandRU\data.json. Existing settings and saved data must be preserved during updates.

DEVELOPMENT DOCUMENTATION
- PROJECT_PASSPORT.md — architecture, versioning, compatibility and handover instructions.
- CHANGELOG.md — chronological changes and verification status.

LIMITATIONS AND TESTING
- The calendar page is currently a placeholder.
- Windows-only integrations (WinRT media sessions, system tray, global hotkeys, fullscreen detection and GPU telemetry) require runtime testing on Windows 10/11.
- GPU telemetry currently uses NVIDIA nvidia-smi; AMD/Intel telemetry is not implemented.
- The Fixed 11 navigation/design changes have passed source-level structural checks only. The QML engine, interactive page switching, settings scrolling, EXE build and Windows runtime still require testing.

This is a Beta development build.
