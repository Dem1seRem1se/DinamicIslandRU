# Native per-pixel alpha probe (Windows)

This is an isolated diagnostic executable. It does **not** replace the production island or change the main application entry point.

## What it tests

The probe creates a native Win32 popup window with `WS_EX_LAYERED` and presents a 32-bit top-down DIB using `UpdateLayeredWindow(ULW_ALPHA)`. The DIB uses **premultiplied BGRA alpha** (`AC_SRC_ALPHA`).

This bypasses eframe/winit/WGPU window composition completely, so it answers one narrow question first: can Windows display our island-shaped surface with genuine per-pixel transparency on this machine?

## Run

Build on Windows x64:

```powershell
cd rust
cargo build --release --bin native_alpha_probe
.`.`targetelease
ative_alpha_probe.exe
```

The diagnostic window appears near the top of the screen. Use:

- `1` — 0% opacity (the window surface should disappear)
- `2` — 40% opacity (desktop should clearly show through)
- `3` — 100% opacity
- `Esc` — exit

The executable is also uploaded as the `DynamicIslandRU-NativeAlphaProbe` GitHub Actions artifact.

## Important limitation

This first stage is a CPU-rendered Win32 proof of concept, not yet the production WGPU island. If the three opacity states work correctly, the next engineering stage is to connect the existing island renderer to a composition-capable native surface (or copy its premultiplied BGRA output into this layered-window path). The current production window remains untouched until that integration is separately validated.
