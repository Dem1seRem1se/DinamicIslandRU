DYNAMIC ISLAND RU 0.1.0 BETA — WINDOWS / PYSide6 + QML

REQUIREMENTS
- Windows 10/11 x64
- CPython 3.13 x64 (recommended and selected explicitly by install.bat)
- Internet access for the first dependency installation

INSTALL AND RUN
1. Extract the complete folder to a writable location.
2. Run install.bat and wait for dependency installation to finish.
3. Run run.bat.

BUILD EXE
1. Run install.bat first.
2. Run build_exe.bat.
3. The executable is created at dist\DynamicIslandRU\DynamicIslandRU.exe.
4. Distribute the entire dist\DynamicIslandRU folder, not only the EXE.
5. The EXE build must be performed on Windows.

PYTHON
The installer deliberately selects Python 3.13. It does not use Python 3.15.
Python 3.15 may remain installed; it is not used by this project installer.

DATA
User data remains in %APPDATA%\DynamicIslandRU\data.json. Existing settings are not deleted by reinstalling the application.

CONTENTS / LIMITATIONS
The project uses PySide6 and Qt Quick/QML. Some Windows-only features (WinRT media sessions, tray, global hotkeys, fullscreen detection and GPU telemetry) require runtime testing on Windows 10/11. AMD/Intel GPU telemetry is not implemented in this build. The calendar page is still a placeholder.

This is a Beta development build. A successful Python syntax check does not prove that the Qt GUI or Windows integrations run correctly.


ИСПРАВЛЕНИЯ 0.1.1 Beta
- Приветственный заголовок перенесён в верхнюю часть окна.
- Навигация переработана: пункты разделов являются кнопками, порядок страниц синхронизирован с StackLayout.
- Динамический остров раскрывается по кнопке +/- с увеличением ширины и высоты; отображается исполнитель.
- Сворачивание окна отправляет приложение в трей (если включено); команда закрытия завершает приложение.
