OVERLORD — RESPONSIVE & MULTI-MONITOR SPEC
Files:
25_Responsive_MultiMonitor_Dark.svg
26_Responsive_MultiMonitor_Light.svg

Window layout:
- Compact breakpoint: below 1080 logical px; collapse sidebar to icon rail or provide an explicit toggle.
- Standard breakpoint: 1080–1439 logical px; keep sidebar and single-column content where needed.
- Wide breakpoint: 1440 logical px and above; allow multi-column dashboard panels.
- These are starting design thresholds; validate against minimum window sizes and actual content.
- Main content scrolls independently from the navigation rail.
- Never hide navigation actions below the fold without scroll access.

DPI and coordinates:
- Use per-monitor DPI-aware logical coordinates.
- Recompute layout when the window moves between displays with different scaling.
- Support mixed scaling and negative virtual-desktop coordinates.
- Avoid assuming the primary display starts at (0,0).
- Preserve user-selected display identity where possible; recover gracefully if a display disconnects.

Island placement:
- Resolve target display from the selected monitor setting.
- Clamp island bounds to the target display's work area / safe region.
- On monitor changes, animate or reposition without leaving an orphan window.
- Persist monitor identity and relative anchor, not stale absolute pixel coordinates.
- Respect fullscreen and borderless-game suppression rules.

Refresh and rendering:
- Query refresh rate for the display hosting the island.
- Prefer the rendering framework's vsync / frame callback scheduling.
- Do not use a fixed 60 FPS timer when the target display is 144 Hz or higher.
- Avoid rendering when content is unchanged; throttle background updates.
- Keep animation duration time-based, not frame-count-based.
- Respect reduced motion and power-saving conditions.

Acceptance tests:
- 100%, 125%, 150% scaling.
- Primary and secondary display with different resolutions and refresh rates.
- Secondary display positioned left or above primary (negative coordinates).
- Hot-plug / disconnect selected monitor.
- Move app window and island independently between displays.
- Fullscreen game suppression and restore.
- Verify no clipping, blur, or stale coordinates.
