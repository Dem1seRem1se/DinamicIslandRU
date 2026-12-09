# Native layered island — integration design

## Decision

The Windows prototype proved that `WS_EX_LAYERED + UpdateLayeredWindow(ULW_ALPHA)` with a top-down 32-bit premultiplied-BGRA DIB gives correct per-pixel transparency on the target machine. The production island should use this proven presentation path rather than keep tuning the current eframe viewport alpha.

## Target architecture

- Keep the existing eframe/WGPU main application window unchanged.
- Replace only the floating island viewport with a dedicated native Win32 layered popup window.
- Keep the island's UI model and business logic (tasks, media, focus timer, calendar, widget order/visibility, design settings) independent from the window backend.
- Render the island UI into an off-screen WGPU texture.
- Copy the finished frame to a CPU-readable staging buffer, convert/copy rows to top-down premultiplied BGRA, and submit those pixels to `UpdateLayeredWindow`.
- Drive repaint/readback/presentation from the existing island repaint cadence. Keep the existing animation clock and request repaint while shimmer/transition animations are active.
- Use `SetWindowPos` for position/topmost behavior and Win32 hit-testing for dragging/click-through policy.

## Why this is not a one-line HWND flag

The existing floating island is an eframe deferred viewport. Its WGPU renderer owns a DXGI swapchain and presents directly to that HWND. `UpdateLayeredWindow` instead requires a complete CPU-visible premultiplied-BGRA frame. Merely adding `WS_EX_LAYERED` to the eframe HWND does not convert the DXGI swapchain into that data path, and mixing the two presentation methods on one HWND is unsafe.

The correct seam is an off-screen renderer owned by the island backend, not a patch to the main application's HWND. The native alpha probe remains a separate executable and regression reference.

## Implementation stages

1. **Confirmed:** native Win32 alpha probe works at 0%, 40%, and 100% on the user's Windows machine.
2. **Next:** extract island content generation from the deferred viewport closure into a reusable island UI function/state object. Do not duplicate timer/media/widget logic.
3. Build an off-screen WGPU renderer for that UI and a staging-buffer readback path. Handle 256-byte row alignment and BGRA/RGBA channel ordering explicitly.
4. Add the Win32 layered-window presenter. Premultiply RGB by alpha exactly once; pass the resulting BGRA buffer to `UpdateLayeredWindow`.
5. Add resize/scale/monitor movement and pointer/keyboard forwarding. Verify no focus stealing and preserve click/drag behavior.
6. Only after visual and interaction parity, remove the old island viewport path.

## Acceptance tests

- 0%, 40%, and 100% opacity match the diagnostic probe.
- Transparent pixels remain truly transparent; no white haze, black rectangle, or square corners.
- Text, cards, shader effects, and shadows remain antialiased.
- Existing widget order/visibility, task/media/focus controls, dragging, monitor positioning, and topmost behavior continue working.
- Animation stays smooth at 60/120/144 Hz without unbounded GPU readback stalls.
- Main application window and system tray remain unchanged.

## Safety

This branch is an integration work branch based on the current candidate changes. Do not merge it until the Windows build and all acceptance tests pass. Do not publish a release from this branch.
