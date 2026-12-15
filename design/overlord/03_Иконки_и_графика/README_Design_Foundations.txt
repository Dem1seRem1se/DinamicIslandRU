OVERLORD — DESIGN FOUNDATIONS AND NOTIFICATIONS

10_Design_Foundations.svg
Shared visual tokens: typography scale, spacing rhythm, corner radii, semantic color roles and layout rules. The same geometry applies to both themes; only semantic color values change.

11_Notification_States.svg
Dark notification states: standard, important and critical.

12_Notification_States_Light.svg
Light equivalents with the same hierarchy and geometry.

FOUNDATION RULES
- Base spacing unit: 4 px. Common steps: 4, 8, 12, 16, 24, 32, 48.
- Default page inset: 24 px. Default component gap: 16 px.
- Corner radii: 8 px compact controls, 14 px fields/cards, 22 px large surfaces, pill for capsules.
- Typography: 11 label, 13 secondary, 15 body, 18 title, 22 heading, 28 heading large, 36 display.
- Semantic colors: background, surface, elevated, accent, success, warning, error. Avoid using severity colors as decoration.
- Standard notifications should not interrupt. Important notifications may request attention. Critical notifications are reserved for security or system-critical events.
- Limit visible toast stack to 3; provide a notification center for older items.
- Respect reduced-motion settings and keyboard navigation. Do not rely on color alone to communicate severity.

IMPLEMENTATION
Keep tokens centralized in one theme definition. Components consume semantic roles rather than hardcoded hex values. Dynamic text, icons and live telemetry must remain native UI elements, not rasterized into SVG assets. These files are design references, not executable interface code.