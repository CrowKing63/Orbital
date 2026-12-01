# Settings Window Design Improvement Plan (Rust)

Status: superseded (2026-12-01) by `rust-ui-redesign-spec.md` — full Rust UI rewrite covering all surfaces; D1–D4 resolved there (D1 Option 1, D2 yes-mask, D3 keep single button, D4 deferred). Kept for history.
Scope: `orbital/src/settings.rs` (+ `themes.rs` if tokens change). No behavior changes beyond what a visual item requires, except where noted.

## Baseline

- Current implementation: commit 406171f ("card-based UI with consistent section frames") — two-pass card painter (sizing pass + render pass), `form_row` label/control rows, centered 700×860 window (min 560×620), vertical ScrollArea with AlwaysVisible bar, lavender accent `#C4B5FD`.
- Design reference: WPF `SettingsWindow.xaml` + `Themes/Dark.xaml` / `Light.xaml` tokens. The Rust version intentionally uses the lavender accent (`#C4B5FD`) instead of WPF blue (`#60A5FA`) — that direction is established and stays.

## Findings (verify before acting)

- **F1 — Border/separator alpha suspect.** `card_border()` and `separator_color()` use `Color32::from_rgba_premultiplied(0xC4, 0xB5, 0xFD, 0x44)` in dark mode. This is the exact pattern flagged in the orbital-dev skill (`references/egui-demos.md`, "Border visibility") as producing nearly invisible borders (premultiplied RGB not scaled by alpha). Capture the current window first; if the border reads fainter than intended, switch to `Color32::from_rgba_unmultiplied_const` with a tuned alpha.
- **F2 — API key is plain text.** `draw_api` uses a plain `TextEdit`; WPF masks with `PasswordBox` (●). Both a design and security difference.
- **F3 — No provider concept.** Rust config has only `api_base_url` + `model_name`; WPF offers a Provider combo (OpenAI / OpenRouter / Custom). Feature gap, not a styling issue.
- **F4 — Title dot is solid lavender.** WPF brand mark is a radial-gradient glow dot; the Rust version draws a flat 9px circle.

## Improvement items

### A. Color and border (verify → fix)

| # | Item | Detail |
|---|------|--------|
| A1 | Card border + separator | Re-capture baseline. If faint: `from_rgba_unmultiplied_const` with target alpha ~0x80–0xA0 dark; light theme stays neutral gray (`#E2E2E2`) or gets the same lavender treatment at matching strength. |
| A2 | Title dot | Optional subtle radial gradient / glow in lavender (egui: two concentric circles, inner brighter). Keep 12px footprint. |
| A3 | Light theme pass | After A1, verify section-title (`#7C63C9`) and border contrast on white cards; adjust light values only if they fail. |

### B. Form details

| # | Item | Detail |
|---|------|--------|
| B1 | API key masking | Mask input (●) while typing, keep the "set" status label. egui: custom `TextEdit` via password-like rendering or a masked proxy buffer — implementation detail chosen during work. **Decision pending (D2).** |
| B2 | Hotkey capture | Current: single button ("Press a key…"). WPF: Ctrl/Alt/Shift checkboxes + key box + Clear. **Decision pending (D3).** |
| B3 | Combo widths | Appearance combos are full-width (`f32::INFINITY`); WPF uses fixed 200px. Recommendation: fixed ~200–240px for Theme/Language; keep popup-position combo full-width (longer labels). |
| B4 | Triggers block | Keep merged inside the General card (current) rather than a separate WPF-style card — less vertical space, same information. No change unless user objects. |

### C. Actions card (largest fork)

Current: one inline row per action — icon, name field, result-action combo, Sel/Clean checkboxes, up/down/delete buttons, prompt-format field below.
WPF: `ListView`/GridView (Icon / Name / Prompt / Output columns) + footer Move Up/Down/Delete/Edit buttons + separate edit dialog (`ActionEditDialog.xaml`).

- **Option 1 — Keep inline rows, polish.** Align columns across all rows (fixed widths for icon/name/combo/toggles/actions), consistent row height, hover fill on the whole row, keep add row + export/import row as-is. Small scope; matches the minimal direction.
- **Option 2 — WPF-style grid + edit dialog.** Column headers, selection model, footer button bar, new child-process edit dialog (ActionEditDialog equivalent). Larger scope: new window process + config plumbing.

**Decision pending (D1).**

### D. Footer / chrome

| # | Item | Detail |
|---|------|--------|
| D1 | Save/Cancel buttons | Keep accent-filled Save + weak Cancel. Verify hover/pressed states render with the A1 border change. |
| D2 | Status text | Success ("Saved") auto-clears after ~4s; errors persist until next action. Minor, no decision needed. |

## Out of scope (unless decided otherwise)

- Provider feature (F3) — separate work order if wanted.
- i18n key additions beyond what the chosen items require.
- Overlay/popup windows — this plan is settings window only.

## Verification protocol

1. Baseline capture first: build (`cargo build --release` in `orbital/`, `taskkill /F /IM Orbital.exe` if running), launch the settings child process, screenshot dark + light.
2. One targeted change group per iteration (A → B → C), re-capture after each.
3. Bounds sanity via ctypes `GetWindowRect` probe; border visibility judged from the capture, not from computer_use vision of a small window.
4. User manual verification of the final state before commit (standing rule). Doc committed ahead is fine.

## Open decisions

- **D1.** Actions card: inline rows + polish (Option 1) vs WPF-style grid + edit dialog (Option 2)?
- **D2.** API key masking: add?
- **D3.** Hotkey capture: keep single button vs WPF modifier checkboxes + key box?
- **D4.** Provider combo (F3): in scope now or deferred?
