OVERLORD — APP SHELL
Files:
19_App_Shell_Dark.svg
20_App_Shell_Light.svg

Purpose:
- Defines the shared desktop application frame.
- Sidebar navigation, workspace header, status indicator, profile area.
- Dashboard content composition and quick-action entry points.
- Dark and light theme visual references.

Implementation rules:
- Sidebar navigation must switch the actual page content, not only selected labels.
- On narrow window sizes, sidebar content must remain reachable; use vertical scrolling or a compact/collapsible mode.
- Main content area scrolls independently from the sidebar.
- Keep top-level navigation order consistent across all screens.
- Active navigation uses accent plus shape/contrast, never color alone.
- Status indicators must be backed by real application state.
- Dashboard metrics, tasks and calendar entries must use live application data; SVG values are illustrative only.
- Profile panel is a local workspace identity placeholder, not an account/login requirement.
- Keyboard focus, hover, pressed and disabled states must be implemented in the app.
- Responsive layout must preserve usable minimum widths and avoid clipped lower navigation items.

Design tokens:
Accent purple; spacing scale 4/8/12/16/24/32/48; radii 8/14/22/pill.
