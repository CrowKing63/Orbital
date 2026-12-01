# Orbital Settings Window — Design Brief (Functional Spec)

Status: ready for design commission (2026-12-01). This brief defines WHAT the settings window contains and HOW it behaves. Visual design (color, typography, corner radii, spacing aesthetics, iconography style) is intentionally out of scope — you own those decisions. Structural facts (window size, zone order, control inventory, states) are constraints, not suggestions.

Reference implementation for behavior: `orbital/src/settings.rs` (egui). The brief below mirrors it exactly; if a detail is missing here, the code wins.

## 1. Window contract

- Native Windows window, title "Orbital Settings", centered on open, resizable.
- Default client size: 700×860. Minimum: 560×620.
- When content exceeds the viewport height, the content zone scrolls; header and footer stay pinned.
- The window is a standalone process (`orbital.exe --settings`); it does not share state with the main app until Save is pressed.

## 2. Zone structure (top to bottom)

1. **Header** — fixed, ~54px tall, separated from content by a hairline rule.
   - Left: brand mark, product name "Orbital", version string (e.g. `v0.5.3`).
   - Right: GitHub link (opens https://github.com/CrowKing63/Orbital), then an Exit button.
2. **Content** — scrollable column of 5 section cards, in this fixed order: API → Appearance → General → Result Popup → Actions.
   - Each card: a small heading at top-left, then rows.
   - Row anatomy: label column (left, ~150px wide, top-aligned, wrapping) + control area (right, fills remaining width).
3. **Footer** — fixed, ~72px tall, separated from content by a hairline rule, visually distinct from the scroll area.
   - Left: status message area (may be empty).
   - Right: Cancel button, then Save button (Save is the primary action).

## 3. Section: API

| # | Label | Control | Notes |
|---|-------|---------|-------|
| 1 | Base URL | Single-line text field | Free-form URL string |
| 2 | Model | Single-line text field | Free-form model name |
| 3 | API key | Password field (masked) | Never shows the stored value. When a key is already configured, a "set" indicator (checkmark + word) appears to the right of the field. Field stays empty on load; typing a new key and saving replaces it; leaving it empty keeps the existing one. |

## 4. Section: Appearance

| # | Label | Control | Notes |
|---|-------|---------|-------|
| 1 | Theme | Segmented single-select: Dark / Light / System (in that order) | Live-applies immediately on change — no Save needed; the whole window re-themes on the spot. |
| 2 | Language | Dropdown, ~220px wide | 10 options shown in their own language: English, 한국어, 日本語, 中文, Español, Français, Deutsch, Português, Русский, Italiano. |

## 5. Section: General

| # | Label | Control | Notes |
|---|-------|---------|-------|
| 1 | Run at startup | Toggle switch | Tooltip = the label text. |
| 2 | Enable sound effects | Toggle switch | Same tooltip rule. |
| — | — | Sub-heading "Popup triggers" (in-card divider, not a row) | Visually groups the next four rows. |
| 3 | Drag trigger | Toggle switch | |
| 4 | Double-click trigger | Toggle switch | |
| 5 | Long-press trigger | Toggle switch | |
| 6 | Keyboard selection trigger | Toggle switch | |
| 7 | Keyboard shortcut | Hotkey capture button + Clear button | See §7 for behavior. |

## 6. Section: Result Popup

| # | Label | Control | Notes |
|---|-------|---------|-------|
| 1 | Position | Dropdown, full control width | 4 options: Bottom-right, Near cursor, Near selection, Near action bar (localized). |
| 2 | Auto-close | Toggle switch | |
| 3 | Auto-close seconds | Slider, range 1–120 | Disabled (dimmed, non-interactive) whenever Auto-close is off. |

## 7. Section: Actions

The actions section manages the list of popup action buttons (ordered; order = display order in the overlay).

**Add row** (top of section): text field (~220px) + Add button.
- Empty name → error status "Button name is required" (localized key `Str_ButtonNameRequired`); nothing added.
- Duplicate name (case-insensitive match against existing) → error status; nothing added.
- On success: new action appended with defaults — no icon, prompt format `{text}`, result action `Popup`, display mode TextAndIcon, requires-selection unset, clean-output off. Input field clears.

**Action row** (one card-in-card per action, stacked, 4px gaps):

Row 1 (horizontal):
| Element | Control | Notes |
|---|-------|-------|
| Icon preview | 24px cell | Shows the icon glyph; empty icon renders as a placeholder dot. Icons may be Material Design Ligatures glyphs (U+E000–U+F8FF) or plain text. |
| Name | Text field (~130px), editable in place | Renaming live-updates the action. |
| Result action | Dropdown | 9 values: Replace, Copy, Popup, Browser, DirectCopy, Cut, Paste, SimulateKey, SelectAll (localized). |
| Requires selection | Toggle switch | Tooltip `Str_RequiresSelection`. Tri-state on disk (unset/on/off) but presented as boolean. |
| Clean output | Toggle switch | Tooltip `Str_CleanOutputTooltip` — strips AI-added commentary from output. |
| Move up | Icon button | Disabled for the first action. |
| Move down | Icon button | Disabled for the last action. |
| Delete | Icon button, danger-tinted | Removes the action immediately (no confirmation). |

Row 2 (indented to align under the name field): "Prompt" label + full-width single-line text field for `prompt_format` (tooltip `Str_PromptHint`). This is where `{text}` / `{selection}` placeholders live.

**Pack row** (bottom of section): path text field (~320px) + 3 buttons:
- Export → writes the action list as JSON to the path; success/error status message.
- Import (merge) → merges imported actions into the current list by name.
- Import (replace) → replaces the entire list with the imported one.
All three report results via the footer status area.

## 8. Footer behavior

- **Status area**: shows the latest message from any action in the window.
  - Success messages auto-clear after 4 seconds.
  - Error messages persist until the next action overwrites them.
- **Save**: validates + persists everything (config file, DPAPI-encrypted API key if a new one was entered, run-at-startup registration). On success: status "Saved", API-key field clears. On failure: error status with reason; window stays open.
- **Cancel**: closes the window without persisting any changes made in this session.
- **Exit (header)**: closes the window and signals the main app to quit (exit code 42).

## 9. Hotkey capture behavior (General §5 row 7)

- Clicking the hotkey button enters capture mode: the button label becomes "Press a key…" and is visually emphasized.
- While capturing: pressing Esc cancels (back to previous value); pressing any supported key commits modifiers + key and exits capture mode; unsupported keys are ignored (capture continues).
- Supported keys: A–Z, Enter, Esc (only as cancel), Space, Tab. Modifiers: Ctrl, Alt, Shift (any combination).
- Displayed when not capturing: `Modifiers + Key` joined with " + ", e.g. `Ctrl + Alt + K`; if nothing is set, shows `None`.
- Clear button: resets to no hotkey immediately.

## 10. i18n

Every visible string resolves through the `Str_*` key table for the active language (fallback = English). Keys in use by this window: `Str_TrayExit`, `Str_GitHubLink`, `Str_Save`, `Str_Cancel`, `Str_ApiSettings`, `Str_ApiBaseUrl`, `Str_Model`, `Str_ApiKey`, `Str_Appearance`, `Str_Theme`, `Str_ThemeDark`, `Str_ThemeLight`, `Str_ThemeSystem`, `Str_Language`, `Str_General`, `Str_RunAtStartup`, `Str_EnableSoundEffects`, `Str_PopupTriggers`, `Str_TriggerDrag`, `Str_TriggerDoubleClick`, `Str_TriggerLongPress`, `Str_TriggerKeyboard`, `Str_KeyboardShortcut`, `Str_Clear`, `Str_ResultPopup`, `Str_PopupPosition`, `Str_PopupPositionBottomRight`, `Str_PopupPositionNearCursor`, `Str_PopupPositionNearSelection`, `Str_PopupPositionNearActionBar`, `Str_PopupAutoClose`, `Str_PopupAutoCloseSeconds`, `Str_Actions`, `Str_AddAction`, `Str_ButtonNameRequired`, `Str_ActionReplace`, `Str_ActionCopy`, `Str_ActionPopup`, `Str_ActionBrowser`, `Str_ActionDirectCopy`, `Str_ActionCut`, `Str_ActionPaste`, `Str_ActionSimulateKey`, `Str_ActionSelectAll`, `Str_RequiresSelection`, `Str_CleanOutputTooltip`, `Str_Prompt`, `Str_PromptHint`, `Str_Export`, `Str_Import`. Design for the longest localized form of each string (German/Russian tend to be longest) — no fixed character budgets.

## 11. Hard constraints (non-negotiable)

- Section order and row order as listed; do not regroup sections.
- Header/footer pinned; only content scrolls.
- Theme change is live (no Save required); everything else requires Save to persist.
- Disabled states must be visually unambiguous: slider when auto-close off, move-up on first action, move-down on last action.
- Toggles and icon buttons keep tooltips (label text / tooltip key).
- Works at the 560×620 minimum without horizontal clipping: rows wrap or compress, never truncate labels mid-word without wrapping.

## 12. Out of scope for this brief

- Overlay pill UI and result popup window (separate surfaces, separate commissions).
- Any behavior change — this is a visual redesign of the existing feature set only.
- Token values (the color/typography scale already exists; you may remap controls onto it or propose changes, but the control inventory above does not change).
