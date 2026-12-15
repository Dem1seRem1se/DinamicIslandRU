OVERLORD — FOCUS & MEDIA KIT
Files:
23_Focus_Media_Dark.svg
24_Focus_Media_Light.svg

Focus:
- Focus countdown is driven by a monotonic timer, not wall-clock time.
- Pause/resume preserves remaining duration; reset asks for confirmation only if a session is active.
- Session durations are configurable. Defaults shown here are illustrative.
- Focus state must synchronize with island compact/expanded presentation.
- Notifications during focus respect user-configured quiet mode.

Media:
- Read metadata, artwork, duration and playback state from the active Windows media session.
- Prefer Yandex Music when the user-configured source priority says so; otherwise use the active session.
- Compact island shows track, artist, artwork thumbnail and transport controls only.
- Do not add a seek slider to the compact island.
- Expanded player may show progress, previous/play-pause/next, queue and output device.
- Volume and output routing belong to expanded media/system controls, not compact island.
- Never display placeholder track metadata when no session is available; show a clear empty state.
- Handle session changes, missing artwork and stale metadata without crashing.
- All controls must reflect real playback state and report failures.
