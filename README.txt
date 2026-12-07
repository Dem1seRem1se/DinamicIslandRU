DYNAMIC ISLAND RU 0.1.0 BETA FIXED 2 — WINDOWS / PYSide6 + QML

REQUIREMENTS
- Windows 10/11 x64
- CPython 3.13 x64 (recommended and selected explicitly by install.bat)
- Internet access for the first dependency installation

INSTALL AND RUN
1. Extract the complete folder to a writable location.
2. For one-step setup and EXE compilation in a single console, run setup_and_build.bat.
3. To install dependencies only, run install.bat; then use run.bat to start the application.

BUILD EXE
1. Recommended: run setup_and_build.bat to create the environment, install dependencies and compile in one console.
2. Alternatively, run install.bat first and then build_exe.bat.
3. The executable is created at dist\DynamicIslandRU\DynamicIslandRU.exe.
4. Distribute the entire dist\DynamicIslandRU folder, not only the EXE.
5. The EXE build must be performed on Windows.

PYTHON
The installer deliberately selects Python 3.13. It does not use Python 3.15.
Python 3.15 may remain installed; it is not used by this project installer.

DATA
User data remains in %APPDATA%\DynamicIslandRU\data.json. Existing settings are not deleted by reinstalling the application.

DEVELOPMENT DOCUMENTATION
- PROJECT_PASSPORT.md — architecture, versioning rules, compatibility requirements and handover instructions for continuing development.
- CHANGELOG.md — chronological list of changes and verification status.

CONTENTS / LIMITATIONS
The project uses PySide6 and Qt Quick/QML. Some Windows-only features (WinRT media sessions, tray, global hotkeys, fullscreen detection and GPU telemetry) require runtime testing on Windows 10/11. AMD/Intel GPU telemetry is not implemented in this build. The calendar page is still a placeholder.

This is a Beta development build. A successful Python syntax check does not prove that the Qt GUI or Windows integrations run correctly.


ИСПРАВЛЕНИЯ 0.1.0 Beta Fixed 2
- Исправлены ошибки синтаксиса QML в заметках, музыкальном блоке и настройках фона, из-за которых Main.qml не загружался.
- Проверена связка навигации: backend.navigate() обновляет StackLayout через backend.page.
- Сохранено раскрытие острова кнопкой +/-; добавлена версия Fixed 2 в заголовок и интерфейс.
- Закрытие через меню трея использует общий обработчик завершения приложения.
- Сворачивание окна отправляет приложение в трей только при включённой настройке.

ПРИМЕЧАНИЕ О СБОРКЕ
- Предупреждение PyInstaller об отсутствующем Qt labs assetdownloader plugin не относится к используемым импортам Main.qml; в проекте этот модуль не используется. Если сборка завершается успешно, само предупреждение не является причиной ошибки запуска.
- Сборка и проверка EXE должны выполняться на Windows 10/11.
