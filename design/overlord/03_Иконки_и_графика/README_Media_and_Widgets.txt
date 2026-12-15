OVERLORD — MEDIA AND SYSTEM WIDGETS

07_Media_Control_Kit_тёмная.svg — dark media layouts.
08_Media_Control_Kit_светлая.svg — light media layouts.
09_System_Widgets_Kit.svg — weather, battery, performance and quick-toggle concepts.

MEDIA BEHAVIOR
- Compact island: track title, artist, artwork thumbnail and essential transport controls.
- Compact island intentionally has no seek/progress scrubber.
- Expanded player: artwork, title, artist, progress, previous/play-pause/next, output device and queue.
- Volume/output controls belong to expanded media experience or dedicated system panel.
- Do not invent track metadata; bind to Windows media session data.

SYSTEM WIDGETS
Weather requires a configured weather source and location permission/settings.
Battery uses Windows power status APIs.
CPU/GPU/RAM values must be live telemetry, not design placeholders.
Quick toggles must reflect actual Windows state and only expose actions supported by the OS and permissions.

IMPLEMENTATION NOTES
These SVGs are visual references. Build native Rust/wgpu components from shared design tokens. Keep layout, state and data separate. Use one theme palette source for light/dark. Avoid embedding live values in textures. The sample values and track are placeholders only.