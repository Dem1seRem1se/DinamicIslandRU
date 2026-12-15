OVERLORD — INTERACTION STATES
Files:
21_Interaction_States_Dark.svg
22_Interaction_States_Light.svg

State inventory:
- Empty: short explanation and one clear next action.
- Loading: skeleton placeholders; avoid blocking the whole window for local operations.
- Success: concise confirmation, dismiss automatically after a short interval.
- Warning: explain the consequence and provide a safe next step.
- Error: state what failed, preserve user input, provide retry or recovery.
- Confirmation: reserve modal dialogs for destructive or consequential actions.
- Context menu: keyboard accessible, dismiss on Escape/outside click, keep within screen bounds.

Behavior:
- Never show success before the operation actually completes.
- Destructive actions require explicit confirmation and clear object naming.
- Do not use color as the only severity signal; pair icon, label and text.
- Toast notifications must not cover primary controls; stack at most three.
- Loading skeletons should match the final layout to prevent visual jumps.
- Respect reduced-motion settings; no endless high-frequency animation.
- Error copy should be actionable and must not expose raw stack traces to normal users.
- Preserve form contents after validation or persistence errors.
