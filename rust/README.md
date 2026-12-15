## 0.8.0-dev.1 — автоматизация и диагностика

Рабочая ветка: `0.8.0-integrations`. Добавлены локальные автоматизации и приватная диагностика: отчёт с allowlist технических метаданных, предпросмотр JSON и локальное сохранение в `reports/`. Предпросмотр сбрасывается при изменении описания; графический backend записывается без названия GPU-адаптера. Личные данные приложения (заметки, задачи, календарь, уведомления), локальные пути, имя пользователя/ПК и токены в отчёт не включаются. Кнопка «Подготовить отправку» сохраняет JSON и открывает заполненный черновик GitHub Issue; пользователь вручную прикрепляет файл и подтверждает отправку. Приложение не использует токен и не отправляет данные в фоне. CI run `49477184231` успешно прошёл для первой реализации; для итогового кода выполняется единый CI run `49477849674` (предыдущий промежуточный run `49477843075` автоматически отменён concurrency policy); ручная проверка Windows не проводилась.

<!-- PROJECT IDENTITY: PROJECT OVERLORD / Dynamic Island RU -->
> **PROJECT OVERLORD** — кодовое имя проекта.  
> **Продукт:** Dynamic Island RU (официальное название приложения сохраняется).  
> **Владелец и автор проекта:** Dem1seRem1se.  
> **Технический руководитель и основной ИИ-разработчик:** Саныч (ChatGPT, GPT-6).  
> **Приглашённый ИИ-консультант:** Клодыч Лимитыч (Claude) — дважды помогал разбирать сложные ошибки.  
> **Роль Саныча:** проектирование, анализ архитектуры, подготовка и проверка изменений, сопровождение документации и CI в рамках доступных инструментов.  
> **Примечание об авторстве:** проектом и его решениями владеет Dem1seRem1se; Саныч указан как основной ИИ-участник разработки, а не как человек или юридический соавтор. Клодыч Лимитыч указан как приглашённый консультант с ограниченным подтверждённым вкладом.



## Native island window sizing

The native island resize check compares both width and height independently. This avoids stale window width when switching between layouts that share a height but use different widths. A regression test covers width-only changes, height-only changes and the 1 px tolerance.


## Island modes and built-in tabs

The floating island has a minimal strip, a compact dashboard and a full dashboard. The full panel is 660×296; the expanded compact mode is 460×224. The 460×96 compact panel uses adaptive card widths to prevent horizontal overflow. All dashboard modes share configurable tabs: Overview, Notes, Date, Events, Focus, Music and Tasks. Use + to add an available tab, select a tab to show its summary, and × to remove the selected tab. The chosen tab set is saved in the existing settings.json; older settings files load with defaults. Notes are preview-only in the island and remain editable in the main Notes page. Tasks and calendar entries are managed in their respective main pages.

# PROJECT OVERLORD — Dynamic Island RU (Rust / Native Direct2D Island)

**0.8.0 development:** work is in 0.8.0-integrations (dev version 0.8.0-dev.1). The first automation iteration adds local event triggers for focus completion, media play/pause transitions and new Windows notifications, plus ShowIsland/HideIsland actions. Rules are stored in a separate versioned automations.json with backup recovery; the automation page shows each rule's last trigger. See TEST_PLAN_0.8.0.md.

**Base branch:** `rust/wgpu-prototype` (integrated 0.6.0 + 0.7.0 release line)  
**Current stable branch:** `rust/wgpu-prototype`  
**Application baseline:** `0.7.0` (published stable release; portable ZIP, Setup and SHA256SUMS attached)  
**Current development version:** `0.8.0-dev.1` (automation and integration work in `0.8.0-integrations`)  
**Status:** единственная актуальная и поддерживаемая реализация проекта; Python-ветка `main` устарела и выведена из разработки.

## Прозрачность плавающего острова

The floating island is a separate Win32 popup rendered by Direct2D and presented through DirectComposition with premultiplied alpha. The appearance slider controls glass opacity, glow, sheen, rim and accent. The main app window remains on eframe/egui with WGPU.

## Technology

- Rust 2024
- `eframe 0.38` as the native application shell
- `egui 0.38` for UI
- `egui-wgpu` / WGPU as the backend for the main application window
- Win32 popup window on a dedicated thread for the floating island
- Direct2D for glass, cards and text surfaces
- DirectComposition + DXGI composition swapchain for per-pixel transparency
- DirectWrite for text layout, font selection and rendering
- `windows 0.101` / `windows-numerics 0.101` for Windows APIs
- `chrono` for local system time
- `sysinfo 0.38.4` (component, network and system features) for CPU/RAM, temperature sensors and network throughput
- `reqwest` for background Open-Meteo geocoding and current-weather requests

WGPU remains the renderer for the main eframe window. The floating island owns a native HWND, message loop and Direct2D/DirectComposition resources on a dedicated thread. Only plain snapshots and user actions cross between the main and island threads; COM interfaces remain on the renderer thread.

## Visual direction

The Rust UI is moving toward a restrained graphite / midnight desktop aesthetic: clear text hierarchy, consistent rounded controls, calm blue interaction states and selective glass treatment. The floating island remains the primary expressive surface; the rest of the app uses quieter solid surfaces for readability. The island silhouette is produced by transparent pixels in the DirectComposition swapchain, not by GDI region clipping. DPI changes and monitor moves are handled by the native window.

## Current prototype

- Russian-language application shell with navigation for the eight planned sections.
- Dark visual theme and an initial island preview.
- Separate native Win32 island window with always-on-top and per-pixel transparency.
- Return-to-application control; the main window is hidden while the island is active.
- System clock in the app and floating island.
- Working task list: add tasks, mark them complete and remove them.
- Notes editor with explicit save action.
- Focus countdown timer: configurable 1–180 minutes, start, pause, resume and reset.
- Focus duration is stored in the Rust app data file; the active countdown continues when switching between app sections and resets when the app is closed.
- Windows system media integration through Global System Media Transport Controls: enumerate and select available player sessions, read current track title/artist, playback state and timeline, and send previous/play-pause/next commands. The worker preserves the last valid metadata during transient empty refreshes. When a player exposes a thumbnail, the worker reads it from the WinRT stream (maximum 5 MiB); artwork is cached separately and reused by the Music page and floating island. Missing or unsupported artwork falls back to the music-note placeholder.
- Media controls are available on the Music page; a background worker polls Windows media sessions without blocking the UI. The Music page can switch between detected sessions and shows a display-only progress bar; seeking is intentionally disabled. Automatic selection favors the current active session and Yandex Music, while a manual source choice is retained as long as that player remains available. Polling adapts to playback activity and cached metadata/artwork reduce repeated Windows API work. The floating island reads the selected session's shared snapshot itself, so track metadata continues updating while the main window is hidden.
- Tasks and notes persist in `%APPDATA%\\DynamicIslandRU-Rust-Beta\\data.json` for the 0.7.0/0.8.0 line, separate from both the 0.6.0 data directory and the Python app.

The floating island is now rendered by the native Direct2D path: animated glass gradient, accent glow, sheen, rim, rounded cards, DirectWrite text and cached album artwork. DXGI composition swapchain transparency uses premultiplied alpha. The old egui island viewport and its WGSL shader path have been removed.

Windows system tray is connected: closing the main window hides it instead of terminating the process; the tray menu opens the main app, opens the floating island, or exits completely. The three existing brand assets are used by purpose: `.ico` is embedded into the Windows executable, the full PNG supplies the app/window icon, and the 256px PNG is used by the system tray. The design editor already persists accent color, opacity, glow and corner radius.

## Build on Windows

1. Install the stable Rust toolchain using https://rustup.rs/.
2. Open a terminal in this directory.
3. Run `run.bat` for a debug launch, or `build.bat` for a check and release build.

The first Cargo build downloads dependencies from crates.io. The resulting executable is `target\\release\\dynamic-island-ru.exe`.

## Статус реализации

Ветка `rust/wgpu-prototype` содержит объединённую линию 0.6.0 + 0.7.0; релиз 0.7.0 опубликован. Разработка 0.8.0 ведётся отдельно в `0.8.0-integrations`. Python-ветка `main` устарела и не получает новых функций или исправлений; до её удаления она сохраняется только как архивный исторический снимок. Default branch GitHub ещё требуется переключить на `rust/wgpu-prototype`.

## Windows notification center — 0.6.0 (stable baseline)

The Windows notification listener requires explicit user permission and polls toast notifications asynchronously. Imported notifications are persisted in the app-local history under `%APPDATA%\\DynamicIslandRU-Rust`; the first snapshot is treated as existing history, not new activity. Toast cards are queued separately (maximum 20), can be suppressed globally with the app-local Do Not Disturb mode or per application, and are not shown after an item is read or dismissed. The local history supports search and read-status filters. Bulk history actions are intentionally distinct: **Hide read** marks read entries as dismissed but keeps their records; **Delete read** removes only read local records; **Clear hidden** removes dismissed local records. The seven-day retention policy applies only to local history. Failed local writes are retried independently of the WinRT polling loop; Windows copies remain untouched until the local save succeeds. Optional Windows notification-center cleanup is disabled by default and removes a Windows record only after the local copy has been saved; it does not block the original Windows banner. App-local Do Not Disturb does not change Windows Focus Assist.

## Data safety

The Rust prototype does not access or overwrite the Python app's `%APPDATA%\\DynamicIslandRU\\data.json`. Its stable 0.6.0 application data (tasks and notes) is stored in `%APPDATA%\\DynamicIslandRU-Rust\\data.json`; design settings are stored separately in `%APPDATA%\\DynamicIslandRU-Rust\\settings.json`. Versions 0.7.0 and 0.8.0 continue using the isolated `%APPDATA%\\DynamicIslandRU-Rust-Beta\\` directory originally introduced for beta testing, preserving test data while keeping 0.6.0 data untouched. The 0.8 automation store is automations.json in that directory. Import from the Python app will be an explicit, one-way migration step.

## Built-in widget system — 0.4.0

The 0.4.0 milestone introduced the built-in widget registry, stable IDs, migration of localized legacy IDs, ordering, compact/full visibility and per-widget title/detail settings. Third-party plugins are excluded.

## Additional built-in widgets — 0.4.1 (release candidate)

The 0.4.1 milestone is implemented on the main development branch `rust/wgpu-prototype`. The application, Cargo package and installer now report version `0.4.1`. The release has not been tagged or published.

- The catalogue contains seven cards: Tasks, Music, Focus, Planned events, System, Network and Weather. **Music is the only card enabled by default**; all other cards are added manually in the island builder.
- Date and time are a permanent part of the island header in compact and full modes, not a standalone card or tab.
- Existing calendar identifiers migrate to **Planned events**. Legacy date/time widget identifiers are removed; user-selected cards and their order are preserved. Widget configuration schema is now version 5.
- Compact mode displays up to three cards per page; full mode displays up to four. Arrow controls navigate through the remaining cards without changing their saved order.
- The builder supports adding/removing cards, reordering, independent compact/full visibility and per-card title/detail settings. Its full-panel preview uses horizontal scrolling to keep cards readable.
- Added CPU and RAM sampling, available temperature sensors, network throughput and a Windows internet-connection indicator. GPU metrics and unavailable temperature sensors are explicitly labelled unavailable rather than fabricated.
- Added a weather card backed by Open-Meteo. The user selects a city in Settings; geocoding and current weather requests run in a background thread and refresh every 30 minutes.
- Added tests for widget migration, typed content, paging bounds, upcoming-event time filtering, network-rate formatting and weather-code descriptions.

## Next milestones

- **0.4.1:** implementation and Windows verification complete; release candidate prepared, publication pending explicit approval.
- **0.5.0:** music center, player selection, adaptive media polling, bounded metadata/artwork caches and playback-error feedback implemented; release-candidate packaging and final Windows runtime review pending.
- **0.6.0:** Windows notification center and Do Not Disturb. The toast queue suppresses notifications as soon as they are marked read or dismissed, while preserving their local history. The history view includes non-destructive All / Unread / Read filters and case-insensitive search across application names, titles and message bodies; the search and filter remain active while navigating between app pages.
- **0.7.0:** advanced themes, profiles, design customization and import/export.
- **0.8.0:** application integration/automation and full bug-report workflow.
- **0.9.0:** synchronization architecture for settings and user data, designed with a future Android client in mind.
- **1.0.0:** stable release.

Third-party plugins are excluded. Android development remains postponed while Windows is the active target.

## Verification

Windows CI run [#48749754181](https://github.com/Dem1seRem1se/DinamicIslandRU/actions/runs/48749754181) for commit `07f46b1cac7de6ffff59cc5ed8b4945e6f7f410d` passed `cargo check`, all unit and integration tests, the Windows x64 Release build and EXE artifact upload. The artifact SHA-256 is `d2a0ba050832210fd4f304c7250324709afb7eee2cf3157fe44cf23b21d79fb8`. The user previously completed Windows runtime checks for the 0.4.1 widget milestone; the new 0.5.0 media changes still need final hands-on review. The separate release-candidate packaging workflow builds the portable ZIP and Inno Setup installer, calculates SHA-256 checksums and uploads the packages as artifacts; it does not create a GitHub Release. The 0.5.0 tag and GitHub Release remain unpublished pending explicit approval. The milestone adds `sysinfo 0.38.4` with only the component, network and system features; the weather service reuses the existing `reqwest` dependency.

## Design editor

Implemented controls: four ready-made themes (System Blue, Emerald, Violet and Graphite), accent color, glass opacity, glow strength, corner radius, border strength and animation intensity. Presets update the existing design values and remain fully customizable; animation intensity can be reduced to zero for a static glow. Changes are previewed live and saved separately to `%APPDATA%\\DynamicIslandRU-Rust\\settings.json`; older settings files load the new animation field with a safe default. The Python app's data file is never reused.

## In-app updater

The source repository is public. All active development and releases are maintained on `rust/wgpu-prototype`; the legacy Python branch `main` is no longer developed. A distributed client must never embed a GitHub personal-access token or any shared secret. The release channel must be selected before automatic downloads are enabled. The intended flow is: check a version manifest; show release notes and file size; download to staging; verify SHA-256 and publisher signature; ask a small external updater helper to replace the executable after the app exits; keep the previous binary for rollback; relaunch and confirm the new version. A versioned archive and manifest will support future sidecar assets.


## Windows startup and GitHub release checks

The Settings page can register/unregister the current executable in the current user's Windows Run key. It does not require administrator privileges.

GitHub release checks query the latest published release (including prereleases) for the configured repository. For a private repository, enter a fine-grained personal access token with read-only Contents access. The token is stored in Windows Credential Manager and is never written to the app's JSON settings. For a public repository no token is required.

The app checks for releases at startup and every six hours while running, and also offers a manual check. This milestone displays release metadata only. It does not yet download, verify, replace or install an update. Alpha/prerelease tags are not returned by the GitHub `releases/latest` endpoint.


## GitHub Releases и доступ

Репозиторий проекта публичный. Проверка опубликованных релизов и получение release assets не требуют токена. Поле PAT в настройках оставлено как резерв на случай приватного режима; секрет хранится только в Windows Credential Manager.



## Проверка сборки

Для проверки актуального состояния ветки используется GitHub Actions: `cargo check`, `cargo test` и `cargo build --release` на Windows x64. Последняя подтверждённая проверка: run #31, commit `9a808aa1936ade11aa0570304beae9c1b42cd805` — `cargo check`, `cargo test`, `cargo build --release` и загрузка EXE-артефакта завершились успешно. Workflow использует `actions/checkout@v6` и `actions/upload-artifact@v6` (Node.js 24).


## Windows media integration

The Music page and floating island use the Windows Global System Media Transport Controls session manager (Windows 10 version 1809 or newer). The worker runs outside the UI thread, reads the current session metadata/playback state/timeline and sends play-pause, previous and next commands. Data availability and supported commands depend on the active player exposing a Windows media session. Album artwork is retrieved from the GSMTC thumbnail stream when the player provides it; providers without artwork retain the fallback music-note icon. The session selector enumerates available GSMTC sessions and keeps commands targeted at the selected session. Seeking uses the selected session's reported timeline and clamps requests to its duration; live behavior still depends on player support.


## Обновление зависимостей — 2026-12-07

- Обновлены `keyring` до 4.2.0 (режим совместимого API `v1`), `reqwest` до 0.13.5 (TLS feature `rustls`), `windows` до 0.101.0 и `winreg` до 0.56.
- WGPU используется как транзитивный backend `eframe 0.38.0` только для главного окна; прямые зависимости `wgpu` и `winit` удалены. Зависимость `naga` и отдельный WGSL shader удалены вместе со старым рендерером острова.
- Версия приложения остаётся `0.1.0-alpha.1`.


## Interface, calendar and system page — 2026-12-08

The global dark theme now uses high-contrast text, panel and input backgrounds, and clearer button states. Settings include a persistent proportional/monospace font-family choice and font size (11–24 pt); legacy settings files load with defaults.

The Calendar page stores dated events with time, title and optional details in the existing Rust app-data JSON file. The System page reports OS/architecture, app version and uptime, media-service state, startup state and data/settings paths.

The floating island is initially placed near the top-center of the primary monitor, supports native drag movement, saves its last position separately, and animates between compact and expanded states on hover. Glow layers were reduced to limit transparent-edge artifacts. Actual corner transparency and interaction behavior still require manual validation on Windows.


## macOS-inspired interface refresh — 2026-12-08

The Rust prototype now has a refreshed navigation sidebar, a redesigned home dashboard with shortcuts, and a dedicated Now Playing music surface with larger artwork and playback controls. The progress bar remains display-only; seeking was not introduced. The media polling/interpolation implementation, persisted data formats and paths, and app version `0.1.0-alpha.1` were left unchanged. CI and a manual Windows runtime review are required for final validation.


## Dashboard layout refinement — 2026-12-08

The full island dashboard now allocates more horizontal space to the Now Playing card, separates track metadata from playback controls, and places the progress indicator across the card width. Side cards use balanced widths and matching heights. The scroll area was shortened to preserve room for the tab strip and footer. Media timing, playback commands, persisted data formats and app version 0.1.0-alpha.1 were not changed. Manual Windows runtime validation is still required.


## Island card column constraints — 2026-12-08

The full and compact island dashboards now use independent egui columns so one card cannot consume the width allocated to its siblings. The expanded compact mode height was increased to 260 px to provide more room for its tab content. The minimal capsule and media timer logic were not changed. Windows runtime validation and fresh screenshots are still required.


## Island tabs and dashboard spacing — 2026-12-08

The island tab list now lives in shared application state instead of being recreated from the original settings on every native-island frame. Added/removed tabs are persisted to `settings.json` and restored on the next launch. The full dashboard card area now shrinks to its content height to reduce the excessive blank gap before the tab strip. The minimal capsule and media timer logic were not changed. Windows runtime validation is still required.


## Windows settings persistence and compact columns — 2026-12-08

Fixed settings persistence on Windows: `std::fs::rename` does not replace an existing destination file there, which prevented updated island tabs from being saved. Settings are now written directly after serialization. Compact column sizing now accounts for egui's actual inter-column spacing and prevents card contents from forcing columns wider. The minimal capsule and media timer were not changed. Manual Windows validation is required.


## Liquid Glass interface integration — 2026-12-08

Integrated the Liquid Glass UI into the native Direct2D island: gradient glass body, accent glow, sheen and rim, frosted cards, DirectWrite text, media controls, album artwork, dynamic tabs and focus controls. The main eframe window remains WGPU-backed. CI and Windows runtime validation are required.

## Main application Liquid Glass styling

The main Rust application now shares the floating island's Liquid Glass visual language: translucent graphite/navy surfaces, subtle bright rims, accent-aware interactive controls and consistent spacing. The home hero and quick-access cards use the same glass-card renderer as the island. Navigation, top bar and content workspace use the coordinated palette. This is a presentation-only change; page logic, settings and data storage remain unchanged. Verify the final appearance in the Windows runtime.

## GitHub Releases и распространение Windows

Rust release pipeline находится в `.github/workflows/rust-release.yml`. Push тега вида `v0.1.0-alpha.1` запускает сборку Windows x64 и публикацию GitHub Release с тремя файлами:

- `DynamicIslandRU-Portable-win-x64.zip` — portable-архив с EXE и краткой инструкцией.
- `DynamicIslandRU-Setup-win-x64.exe` — установщик Inno Setup.
- `SHA256SUMS.txt` — SHA-256 контрольные суммы обоих пакетов.

Установщик описан в `rust/installer/DynamicIslandRU.iss` и устанавливает приложение в `%LOCALAPPDATA%\\Programs\\DynamicIslandRU-Rust` без обязательного повышения прав. Пользовательские данные и настройки остаются в `%APPDATA%\\DynamicIslandRU-Rust`, вне каталога установки. Удаление приложения не должно удалять эту папку с пользовательскими данными.

Для первого релиза сначала необходимо проверить Windows release workflow, затем согласовать версию, создать соответствующий тег и отправить его в GitHub. Сам тег и публикация релиза не создаются автоматически из текущей ветки.

Встроенная проверка GitHub Releases сравнивает SemVer при запуске и периодически. Если доступна новая версия, приложение предлагает скачать установщик или portable ZIP. Каждый файл сверяется с SHA-256 из `SHA256SUMS.txt`. Периодическая проверка релизов передаёт состояние найденных assets; имя релиза копируется до перемещения тега в метаданные. Установщик запускается интерактивно после проверки; portable ZIP открывается в Проводнике, после чего приложение нужно закрыть и заменить EXE вручную. Автоматическая замена работающего portable EXE, автоматический перезапуск и rollback пока не реализованы.


## Проверенные загрузки обновлений

См. блок «Встроенная загрузка обновлений» в `PROJECT_PASSPORT.md`: загрузка выполняется в фоне, целостность проверяется по SHA-256 manifest, повреждённые или неописанные в manifest файлы не открываются.

### Защита от повторного запуска

Windows-сборка использует именованный системный mutex. Одновременно может работать только один экземпляр Rust-приложения; повторный запуск завершается до создания окон и значка системного трея. Блокировка общая для portable и установленной сборок в одной пользовательской сессии и освобождается при завершении процесса.


### Защита от повторного запуска и прозрачность

В Windows одновременно работает только один экземпляр Rust-приложения: повторные запуски блокируются системным mutex до создания окон и значка трея. Настройка непрозрачности острова действует в диапазоне 25–100%; значение сохраняется в пользовательском `settings.json`.


## Авторство и лицензия

- Автор проекта: **Dem1seRem1se**.
- Исходный код: https://github.com/Dem1seRem1se/DinamicIslandRU
- Лицензия: MIT.

## Нативный остров Windows

Плавающий остров использует отдельное Win32-окно с Direct2D, DirectComposition и DirectWrite. Главное окно приложения остаётся на eframe/egui с WGPU; рендерер острова работает независимо в собственном потоке.

- COM- и Direct2D-ресурсы создаются и освобождаются в потоке нативного окна.
- Между главным потоком и островом передаются только снимки состояния и события.
- Прозрачная поверхность использует DXGI composition swapchain и premultiplied alpha.
- DirectWrite отвечает за текст, шрифты и кэширование текстовых форматов.
- Окно обрабатывает DPI, смену мониторов, перетаскивание и полноэкранные приложения.
- Частота обновления кадра определяется через частоту дисплея; при потере устройства рендерер пересоздаётся.
- Компактный, расширенный и минимальный режимы используют общую модель задач, музыки, фокуса и вкладок.

Старый egui viewport острова и его WGSL shader path удалены; WGPU остаётся только графическим backend главного окна.


### Consistent card spacing across island modes

The card-spacing control in the island builder now applies to the compact, expanded-compact, and full layouts, as well as the live preview. All layouts use one bounded spacing rule (4–24 px); invalid persisted floating-point values fall back to the default instead of propagating into layout calculations.


### Состав острова по умолчанию (0.4.1)

- В стандартной конфигурации включена только карточка музыки.
- Дата и время постоянно отображаются в верхней панели компактного и полного режимов и не входят в каталог карточек.
- Задачи, фокус, события, система, сеть и погода доступны в каталоге и добавляются пользователем вручную.


## Notification center — 0.6.0 development

The Windows notification center uses `UserNotificationListener` and requires explicit user permission. New Windows toast notifications are imported asynchronously into the local history. The first snapshot is treated as existing history and does not create popup cards.

The floating island can show queued notification cards below its main surface. Card duration is configurable (3–10 seconds), with a short fade/slide transition and a manual dismiss target. The queue is capped at 20 items. Per-application popup preferences can mute a source while retaining its notifications in history; changing a rule also removes matching queued or active cards. When the island is hidden, the active card is returned to the queue; enabling the app-level Do Not Disturb mode clears active and queued cards while preserving imported history.

Optional Windows cleanup removes imported notification entries from the Windows notification center only after the local data file has been saved successfully. It is disabled by default. This does not suppress the original Windows banner. Do Not Disturb is local to Dynamic Island RU and does not toggle Windows Focus Assist.


## Notification center — 0.6.0 work in progress

The local notification history supports per-application popup preferences, Do Not Disturb, read/dismiss actions, and bulk removal of read entries. Bulk cleanup preserves unread notifications and removes matching queued or active island cards. Local history cleanup does not remove original Windows notifications; the separate opt-in Windows cleanup setting is only applied after the local copy has been saved. Windows notification access requires explicit user permission. This feature set is still under development and has not been released.

## 0.7.0 development isolation

All 0.7.0 work is performed on `0.7.0-customization`, created from the 0.6.0 baseline. Do not merge or cherry-pick into `rust/wgpu-prototype` until the user finishes testing 0.6.0 and explicitly approves integration. Design profiles are stored separately in `design-profiles.json`. The constructor supports create, rename, apply, delete, temporary preview/cancel (including island-tab synchronization and preview status), confirmed reset of the selected profile without affecting other profiles, JSON export to clipboard and JSON import from pasted text. Switching appearance never changes tasks, notes, calendar events or notification history. Legacy `settings.json` is used to seed the default profile on first launch.


## Design profile persistence hardening — 0.7.0

The profile store (design-profiles.json) is authoritative; settings.json is maintained as a compatibility mirror. Profile persistence completes before the mirror is updated, so a mirror-write failure does not lose the saved profile and startup can rebuild the mirror. Profile JSON is written to a sibling temporary file and flushed with sync_all before replacement. The previous valid primary is retained as a backup, with a rollback attempt if final replacement fails. Future schema versions are protected in both the primary and backup files. Added tests cover backup rotation and future-schema protection. CI verification is pending.


Recovery regression coverage also simulates a corrupt primary, a valid backup, and a leftover temporary file from an interrupted write. It verifies recovery from the last committed profile store, ignores the incomplete temp file, and preserves the recovered backup after the next successful save.


## Windows notifications and application icon

Fresh Windows notifications imported after the initial listener snapshot are queued and cause a hidden island to open while the main app window is hidden, preserving the app/island exclusive mode. The native window continues to suppress itself over fullscreen applications. Windows notification access must be granted to the app. The new brand artwork source is `assets/Dynamic_Island_RU_Icon.svg`; the embedded `.ico` resource at `assets/Dynamic_Island_RU.ico` has been replaced with the new brand icon; verify it in the next Windows build.


## Responsive media switching (0.7.0)

The Windows GSMTC media worker now handles queued user commands before doing potentially slow metadata/artwork work. Its wait is interruptible by the command channel, so playback controls wake the worker immediately instead of waiting for the next polling timeout. Session selection uses the Windows source App ID rather than a transient list index. Metadata is invalidated after source/track changes, and artwork is fetched only for the selected or active player to avoid unrelated sessions delaying the visible player. CI and real Windows player latency still require verification.


## Актуализация состояния 0.7.0 — 2026-12-14

- Рабочая ветка: `0.7.0-customization`; подтверждённый HEAD на момент актуализации: `7b4a539e238d86e800e8dce3bdf9ed947c047594` (`Improve media command responsiveness and player switching`).
- GitHub Actions run `49082047997` для этого коммита завершился со статусом **success**; job `Check and build Windows x64` завершён успешно. Это подтверждает CI-сборку и автоматические проверки, но не заменяет ручную проверку на реальной Windows.
- В ветке собраны функции профилей оформления (создание, переименование, переключение, предпросмотр/отмена, сброс, JSON import/export, резервное восстановление), автоматическое открытие острова для новых уведомлений Windows и ускоренное переключение медиасеансов.
- Ручная проверка уведомлений, профилей и переключения медиаплееров остаётся в общем пользовательском тестировании. Изменения 0.7.0 объединены в `rust/wgpu-prototype`; текущий релизный цикл выполняется через GitHub Actions.
- Следующий инженерный проход: проверить устойчивость сценариев профилей и уведомлений, затем закрыть обнаруженные регрессии; не менять датчик температуры GPU и не затрагивать пользовательские данные.


## 0.7.0 — bounded notification toast queue

- Вынесено правило помещения новых уведомлений в popup-очередь в тестируемую функцию: первичная синхронизация не всплывает, очередь ограничена 20 карточками, а актуальное состояние истории (DND, прочитано/скрыто, mute приложения) проверяется непосредственно перед постановкой.
- Добавлены unit-тесты первичного снимка, текущих правил видимости, лимита очереди и FIFO-порядка. Изменение не затрагивает формат истории и пользовательские данные.
- Проверка CI для этого коммита ожидается; ручная проверка Windows остаётся частью общего тестирования.


## Актуализация 0.7.0 — 2026-12-14 (очередь уведомлений и версия beta)

- Подтверждённый HEAD до этого изменения: `2fd64f8ffa6b2549a0278c41688bdcaf9944c2cb`; GitHub Actions run `49351629838` завершился **success**: check, unit/integration tests, Windows Release Build и upload executable.
- Исправлена проверка устаревших snapshot-уведомлений: перед показом карточек очередь и активная карточка сверяются с актуальной историей. Прочитанные, скрытые, удалённые, muted и отсутствующие в истории уведомления больше не должны всплывать из старого snapshot.
- Добавлены unit-тесты очистки очереди/активной карточки и сохранения порядка допустимых уведомлений.
- Dev-сборка теперь маркируется как `0.7.0-beta.1` (Cargo package `0.7.0`), чтобы тестер не видел устаревшую версию 0.5.0. Это не GitHub Release и не релизный тег.
- CI для текущего изменения ожидается. Не переносить изменения в `rust/wgpu-prototype`; 0.6.0 остаётся отдельной стабильной веткой.


## Уточнение тестов 0.7.0 — 2026-12-14

- Разделены тестовые данные для прочитанного, скрытого и muted-уведомлений, чтобы каждый сценарий независимо проверялся в тесте очистки snapshot-очереди.
- Документационные комментарии функций очереди приведены к соответствующим функциям.
- Единый пользовательский чек-лист находится в `TEST_PLAN_0.7.0.md`.


## Изоляция тестовой беты 0.7.0 — 2026-12-14

- Выявлен риск совместного использования каталога данных между 0.6.0 и beta-сборкой. Для `0.7.0-beta.1` выделен отдельный каталог `%APPDATA%\\DynamicIslandRU-Rust-Beta`; стабильная версия продолжает использовать `%APPDATA%\\DynamicIslandRU-Rust`.
- Отдельно разделены ключ автозапуска Windows и mutex single-instance, поэтому тестовая beta не должна отключать автозапуск стабильной версии или блокировать её запуск.
- Добавлен unit-тест выбора изолированной идентичности beta/stable. CI ожидается; тестовый чек-лист обновлён.


## Уточнение путей тестовой среды 0.7.0 — 2026-12-14

- В чек-листе исправлено форматирование путей и разделение пунктов; beta хранит данные в `%APPDATA%\DynamicIslandRU-Rust-Beta`, стабильная версия — в `%APPDATA%\DynamicIslandRU-Rust`.


### Native island centering
When the native layout width changes, the window now adjusts its left coordinate to preserve the previous horizontal center rather than anchoring the left edge. This complements independent width/height resize detection. Implementation commit: `838c2da`; CI pending.
