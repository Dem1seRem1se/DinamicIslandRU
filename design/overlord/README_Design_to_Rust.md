# OVERLORD — Design-to-Rust Implementation Specification
Project: Dynamic Island RU / OVERLORD
Design direction: B — Gaming / Control Center
Accent: Purple | Themes: Light + Dark | Target: Rust + wgpu
Status: Visual reference package; not production UI code.

## 1. Design foundations
- Spacing: 4, 8, 12, 16, 24, 32, 48 logical px.
- Page inset: 24 px; common component gap: 16 px.
- Radii: 8, 14, 22, pill.
- Type scale: 11, 13, 15, 18, 22, 28, 36 px.
- Semantic roles: background, surface, elevated, accent, success, warning, error.
- Support both themes through semantic tokens, not hard-coded per-widget colors.

## 2. Application shell
- Sidebar order: Главная, Задачи, Заметки, Календарь, Фокус, Музыка, Система, Настройки.
- Navigation selection must change the actual page content.
- Sidebar and page content scroll independently.
- At compact widths, collapse to an icon rail or provide a toggle; all destinations remain reachable.
- Main window and Dynamic Island are separate surfaces with explicit mutual navigation behavior.

## 3. Verified design-reference map
| Area | Actual files | Rust implementation boundary |
|---|---|---|
| Dashboard / App shell | 01_Экраны/01_Главный_экран_концепт.svg; 19_App_Shell_Dark.svg; 20_App_Shell_Light.svg | AppShell, Sidebar, TopBar, DashboardPage |
| Tasks | 01_Экраны/02_Задачи_тёмная.svg; 03_Иконки_и_графика/13_Productivity_Kit_Dark.svg; 14_Productivity_Kit_Light.svg | TasksPage, TaskList, TaskEditor |
| Notes | 01_Экраны/03_Заметки_тёмная.svg; 04_Заметки_светлая.svg; Productivity Kit pair | NotesPage, NotesList, NoteEditor |
| Calendar | Productivity Kit pair | CalendarPage, MonthGrid, Agenda |
| Focus | 23_Focus_Media_Dark.svg; 24_Focus_Media_Light.svg | FocusPage, FocusTimer |
| Music | 03_Иконки_и_графика/07_Media_Control_Kit_тёмная.svg; 08_Media_Control_Kit_светлая.svg; Focus & Media pair | MediaPage, NowPlaying, Queue |
| System | 01_Экраны/11_Система_тёмная.svg; 12_Система_светлая.svg; 03_Иконки_и_графика/09_System_Widgets_Kit.svg | SystemPage, TelemetryCards |
| Settings | 01_Экраны/13_Настройки_тёмная.svg; 14_Настройки_светлая.svg | SettingsPage, SettingsStore |
| Island | 03_Иконки_и_графика/04_Dynamic_Island_тёмная.svg; 05_Dynamic_Island_светлая.svg; 02_Компоненты/03_Состояния_Dynamic_Island.svg | IslandWindow, IslandState, IslandAnimator |
| Responsive | 25_Responsive_MultiMonitor_Dark.svg; 26_Responsive_MultiMonitor_Light.svg | DisplayManager, DpiService, LayoutEngine |
| Feedback | 02_Компоненты/21_Interaction_States_Dark.svg; 22_Interaction_States_Light.svg | Toasts, Dialogs, EmptyStates, ContextMenus |

Use CATALOG.txt as the source of truth for exact filenames. Some kits combine several screens into one SVG sheet.

## 4. Dynamic Island behavior
- Compact: system time/status and media identity; no seek slider.
- Expanded media: artwork, title, artist, progress, previous/play-pause/next, queue and output controls.
- Focus and notification states are explicit variants.
- No close button on the compact island.
- Use selected monitor work area and DPI-aware logical coordinates.
- Persist monitor identity plus relative anchor, not stale absolute pixel coordinates.
- Handle negative virtual desktop coordinates and display hot-plug.

## 5. Rendering and motion
- Prefer wgpu surface presentation with vsync / frame callbacks.
- Query refresh rate for the display hosting the island; do not hardcode a 60 Hz update loop.
- Animation durations are time-based, not frame-count-based.
- Motion references: expand 220–280 ms ease-out cubic; notification 180 ms; state color 140–180 ms.
- Respect reduced-motion and power-saving modes; avoid continuous rendering when unchanged.

## 6. Data and platform boundaries
- SVG is a visual reference only. Live values must come from application services.
- Media metadata/artwork/playback state come from active Windows media sessions.
- CPU/GPU/RAM/network telemetry comes from real platform APIs.
- Tasks, notes, calendar entries and settings must be backed by persistent storage.
- Never ship demonstration values as live telemetry or fake track metadata.

## 7. Interaction and accessibility
- Show success only after the operation completes.
- Preserve user input after persistence/validation errors.
- Destructive actions require explicit confirmation.
- Toasts: max 3 visible; severity uses icon + text + color, not color alone.
- Keyboard focus, Escape behavior, hover/pressed/disabled states are required.
- Context menus stay within screen bounds and are keyboard accessible.

## 8. Suggested Rust module boundaries
- app::shell — lifecycle, navigation, layout composition.
- design::tokens — theme palettes, spacing, radii, typography.
- design::components — buttons, fields, cards, badges, menus, dialogs.
- island::window — transparent always-on-top surface and placement.
- island::state — compact/expanded/media/focus/notification state.
- island::motion — time-based transitions and reduced-motion behavior.
- display::manager — monitor enumeration, DPI, work areas, refresh rates.
- platform::media — Windows media session bridge.
- platform::telemetry — system metrics providers.
- data::tasks, data::notes, data::calendar, data::settings — persistence and models.
- services::notifications — toast queue, priorities and notification center.

## 9. Acceptance gates
1. Every sidebar item opens the correct content page.
2. Light/dark theme switch updates all semantic tokens.
3. No clipped navigation at minimum supported window size.
4. App and island mutually navigate without duplicate visible windows.
5. Island relocates correctly across mixed-DPI displays.
6. 60/120/144 Hz displays render without a fixed 60 Hz cap where supported.
7. Media compact state has no seek slider; expanded state has full controls.
8. No demo data is presented as real telemetry/media metadata.
9. Persistence errors preserve user input and show actionable recovery.
10. Fullscreen/borderless suppression restores the island correctly.

## 10. Implementation sequence
A. Audit design assets and keep CATALOG.txt current.
B. Implement semantic tokens + reusable components.
C. Implement AppShell and responsive navigation.
D. Implement tasks, notes, calendar, focus and media pages.
E. Implement island state machine and media bridge.
F. Implement display manager and adaptive presentation.
G. Run one consolidated CI build, then one consolidated manual test pass.
