[object Object]

## 20. Обложки музыкальных треков — 2026-12-07

- Медиаслужба GSMTC запрашивает `Thumbnail()` у `GlobalSystemMediaTransportControlsSessionMediaProperties`, открывает WinRT-поток через `OpenReadAsync()` и читает его через `DataReader`.
- Размер обложки ограничен 5 МиБ; пустые, недоступные и слишком большие потоки игнорируются без остановки медиаслужбы.
- В `MediaSessionInfo` добавлено поле `artwork: Option<Vec<u8>>`; декодирование выполняется в UI через `image` (PNG/JPEG/WebP), затем результат кэшируется как `egui::TextureHandle` до смены трека.
- Обложка отображается на странице «Музыка» и в плавающем острове; если плеер не предоставляет изображение или декодирование не удалось, показывается прежний значок ноты.
- Добавлены зависимости `image` и WinRT feature `Storage_Streams`; Python-версия, её данные и номер версии Rust `0.1.0-alpha.1` не изменялись.
- Изменения в `rust/src/main.rs` и `rust/Cargo.toml` отправлены в `rust/wgpu-prototype`; Windows CI должен подтвердить компиляцию, тесты и release-сборку.
