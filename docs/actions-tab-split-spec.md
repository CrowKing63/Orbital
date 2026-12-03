# Actions Tab Split — Quick Actions / AI Actions / Action Pack

Status: approved (2026-12-03)

## Background

The single "Actions" tab mixed all 9 action types into one editable list. Diagnosis:

- Only 3 of the 9 result types use an LLM (Replace / Copy / Popup). The other 6 (Browser, DirectCopy, Cut, Paste, SimulateKey, SelectAll) are fixed behaviors with no prompt and no meaningful Clean toggle.
- The Sel / Clean toggles apply differently per type but were shown identically on every row, so users could not tell which ones applied to their action.
- The Prompt field doubles as the key-name input for SimulateKey — the least intuitive part of the current design.

## Decisions (user-approved)

1. Two new tabs: **Quick Actions** + **AI Actions** (sidebar goes from 5 to 7 entries).
2. Quick Actions are **fixed buttons with an enable toggle only**: no creating, renaming, or reordering. The settings schema gains an `enabled` flag per quick action, with a one-time migration from legacy settings.
3. Overlay button order: **quick actions first (canonical order), then AI actions in list order**.
4. Action pack export/import gets its **own tab**.

## Schema (config.rs)

```rust
pub enum QuickActionKind { DirectCopy, Cut, Paste, SelectAll, Browser, SimulateKey } // PascalCase serde
pub const QUICK_KINDS: [QuickActionKind; 6]; // canonical order = overlay order
pub struct QuickActionConfig { kind, enabled, key_name (default "Enter") }

AppSettings.quick_actions: Vec<QuickActionConfig>   // #[serde(default)] -> absent in legacy files
```

Fresh-install defaults:

- `quick_actions`: Copy / Cut / Paste / Select All / Search **enabled**, Simulate Key **disabled** (key = Enter).
- `actions` shrinks to the 3 AI profiles only (Translate, Summarize, Polish).

### Migration (`migrate_quick_actions`, runs in `load()` when `quick_actions` is absent)

- For each canonical kind: `enabled` = a non-LLM action entry of that type existed in the legacy list; SimulateKey `key_name` = that entry's `prompt_format` (else "Enter").
- Non-LLM entries are removed from `actions`.
- Behavior is preserved exactly: a legacy user whose list contained only AI actions gets all quick actions disabled.

## Runtime (main.rs)

`config::effective_actions(settings)` returns the enabled quick profiles in canonical order, followed by `settings.actions`. Quick profiles are synthesized at trigger time:

- Localized name via i18n (`Str_QuickCopy`, …, `Str_ActionSimulateKey`), fixed MDL2 icon, empty prompt (except SimulateKey → `key_name`).
- `requires_selection`: true for Copy / Cut / Search; false for Paste / Select All / Simulate Key (matches the legacy default rows).
- `clean_output = false`.

Visibility gates (`actions::is_visible`) are unchanged — quicks respect selection and editability, and never require an API key. `visible_actions`, the overlay-click handler, and `apply_llm_result` all resolve indices against the effective list (indices already flow through `visible`, so they stay consistent).

## UI (settings.rs)

Sidebar: API / Appearance / General / Result Popup / **Quick Actions** / **AI Actions** / **Action Pack**. A 14 px top padding is added to the sidebar, and section cards lead with 14 px instead of 10 so content no longer sits tight against the header.

### Quick Actions tab

One row per canonical kind:

```
[toggle] Copy
        Copy selected text to clipboard (no AI)
[toggle] Simulate Key   [Enter ▾]
        Press a key at the cursor position (no AI)
```

Key combo options: Enter, Space, Delete, Backspace, Escape, Tab. Descriptions reuse the existing tooltip strings.

### AI Actions tab

Current edit rows with:

- Result combo limited to Replace / Copy / Popup.
- Sel → labeled mini-toggle "Requires selection"; Clean → labeled mini-toggle "Result only" (own row above the prompt).
- New-action add row and prompt row unchanged.

### Action Pack tab

File path + Export / Import (merge) / Import (replace), moved out of the old Actions tab.

## Action pack format v2

```json
{
  "version": 2,
  "quick_actions": [ { "Kind": "DirectCopy", "Enabled": true, "KeyName": "" } ],
  "actions": [ /* AI profiles only */ ]
}
```

Import accepts both v2 objects and legacy arrays:

- Every entry is still validated (non-empty name, known ResultAction; duplicate names error).
- LLM entries → `actions` (replace or merge-by-name, as before).
- Non-LLM entries → enable the corresponding quick action; a SimulateKey entry's `prompt_format` becomes its `key_name`.
- A v2 replace import also adopts the pack's quick enabled states wholesale.

Known edge: manually adding a non-LLM entry to `actions` in settings.json survives until the next load (it will not migrate, since `quick_actions` is present). The UI combo simply has no matching option for it.

## i18n

New keys added to all 10 locales: `Str_QuickActions`, `Str_AiActions`, `Str_QuickCopy`, `Str_QuickCut`, `Str_QuickPaste`, `Str_QuickSelectAll`, `Str_QuickSearch`, `Str_ResultOnly`, `Str_QuickSimulateKeyDesc`, `Str_PackPath`. The old `Str_Actions` key is kept but unused.

## Tests (tests/phase1.rs)

- Defaults: 3 AI actions, 6 quick entries with 5 enabled.
- `effective_actions`: quicks first in canonical order, then AI actions.
- Migration from a legacy settings shape.
- Pack import: v2 round-trip, legacy-array routing to quicks, validation errors.

## Out of scope

Preset buttons ("+ Translate" etc.), per-instance quick customization, reordering quick actions.
