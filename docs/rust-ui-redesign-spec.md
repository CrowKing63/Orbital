# Rust UI Full Redesign Spec (2026-12-01)

Status: implementing. Supersedes `settings-window-improvement-plan.md` (draft, settings-only). That plan's open decisions D1–D4 are resolved here; the old doc stays for history.

Scope: all three Rust UI surfaces — `orbital/src/settings.rs`, `overlay.rs`, `popup.rs`, plus a shared token system in `themes.rs`. No behavior changes: triggers, config schema, i18n keys, window geometry contracts (overlay 48px pill height + width estimate in `main.rs`, fixed 420×180 popup) all stay.

## Design direction

Minimal / modern (Bear, Ulysses, Pancake register). Lavender accent `#C4B5FD` is the established Rust-version brand override and stays. Dark theme first; light theme gets a full matching pass. One design system shared by all surfaces — today each file hard-codes its own colors with duplicated dark/light branches; that goes away.

## Token system (`themes.rs`)

New `Palette` struct, one per resolved theme, consumed by all three surfaces:

| Token | Dark | Light |
|---|---|---|
| bg (window) | `#1B1B1F` | `#F5F5F7` |
| surface (cards, footer bar) | `#232329` | `#FFFFFF` |
| elevated (inner rows, inputs) | `#2A2A31` | `#F7F7F9` |
| border (hairline) | white @ 10% (unmultiplied) | black @ 8% (unmultiplied) |
| text primary | `#F4F4F6` | `#1D1D20` |
| text secondary | `#A9A9B2` | `#5C5C64` |
| text tertiary | `#7D7D87` | `#8A8A92` |
| accent (fill) | `#C4B5FD` | `#C4B5FD` |
| on_accent | `#211A2E` | `#211A2E` |
| accent_text (headings/links) | `#C4B5FD` | `#7C63C9` |
| success | `#4ADE80` | `#15803D` |
| danger | `#F87171` | `#DC2626` |

Border colors are built with `from_rgba_unmultiplied` (fixes F1 from the old plan: premultiplied lavender borders render fainter than intended).

Type scale (max 4 sizes per screen): title 19/semibold, section heading 11/600 letter-spacing 1.1, body 13, small 12. Spacing on an 8px grid; card radius 14, control radius 8, pill full-round.

## Settings window (`settings.rs` — rewritten)

Window stays 700×860 (min 560×620), centered.

- **Header**: dot + "Orbital" + version left; GitHub link + Exit as ghost buttons right. One hairline below (unmultiplied border token). No other separators in the content area — cards carry their own borders.
- **Cards**: radius 14, surface fill, hairline border, inner margin 20 (was 18). Section heading 11/600 ls 1.1 in accent_text, 12px gap below. Two-pass sizing painter retained (known-good pattern from the baseline commit).
- **Form rows**: label column 150px in secondary color; control fills remaining width.
- **Toggles**: new custom `Toggle` widget (34×20 pill, white knob) replaces all checkboxes — run-at-startup, sound, the four trigger toggles, auto-close. Clickable, hover/pressed states, `widget_info` for accessibility name from the row label.
- **Theme row**: segmented control (3 segments in one rounded group) instead of a combo; selected segment = accent fill + on_accent text.
- **Language row**: fixed 220px combo (old plan B3).
- **Hotkey row** (D3 resolved: keep single-button capture): label button showing current hotkey (ghost; accent-filled while capturing) + Clear ghost button.
- **API card** (D2 resolved: mask the key): `TextEdit::password()` for the API key field, "set" status label retained. Base URL / Model stay plain text fields.
- **Actions card** (D1 resolved: Option 1 — polished inline rows, no grid/dialog):
  - Add row: name field (flex) + "+ add" button in accent fill (the card's primary action).
  - Each action = elevated-fill row, radius 10: line 1 icon preview + name field (flex) + result-action combo (~150px) + "Sel"/"Clean" mini-toggles with hover tooltips + up/down/delete ghost icon buttons (delete in danger color); line 2 weak "Prompt" prefix + full-width prompt field.
  - Export/import row unchanged functionally, restyled as ghost buttons.
- **Footer**: status text left (success auto-clears ~4s per old plan D2 — implemented now), Cancel ghost + Save accent primary right. Footer sits on a surface-filled bar with a hairline above; no floating line segments.

## Overlay pill (`overlay.rs` — geometry untouched)

PILL_H 48 and the main.rs width estimate (chars×7+20, icon 18, gap 10, pad 24) stay valid: fonts (11pt text, 13pt MDL2 icons) and per-button metrics are unchanged. Visual refinements only:

- Border: 1.5px `#C4B5FD` @ ~55% unmultiplied (was a heavy 2.5px premultiplied stroke).
- Glow: blur 22, lavender @ ~35% (softer halo).
- Hover fill @ ~18%, pressed @ ~28%; divider 1px @ ~40%, height 14 (was 18).

## Result popup (`popup.rs` — size contract untouched)

Fixed 420×180 from `main.rs` stays. Layout rewrite:

- Padding 16, radius 12, bg `#202020` @ ~95%, hairline lavender border (unmultiplied).
- Header row: small accent dot + "Result" 12/600 in accent_text.
- Body: **wrapped** text (13pt, wrap width = window − 32) — the current code draws a single unwrapped line that silently overflows the window; wrapping + clip to the body band fixes it.
- Footer: Copy / Close ghost buttons right-aligned in the bottom band (same zone as before).

## Accessibility pass (egui-ui-design skill)

- Contrast ≥ 4.5:1 for text in both themes (tokens above satisfy this; re-verify on capture).
- Every control keyboard-focusable with visible focus (egui default); Escape closes popup/overlay (existing).
- Toggles and icon-only buttons get accessible names via `widget_info` / hover text.
- Verify at 150% zoom: nothing clipped, no overlap (capture check).

## Verification protocol

1. `cargo build --release` in `orbital/` (`taskkill /F /IM Orbital.exe` first if running; MSVC LIB env per skill notes).
2. Launch settings child process → screenshot dark + light via GDI region grab of the window rect (reliable for a 700px window), inspect with vision.
3. Spawn overlay + popup probes, screenshot, then close all probes (WM_CLOSE / dismiss flag) and confirm only the parent remains.
4. Fix what the captures show; re-capture once per surface max.
5. User manual verification before any commit (standing rule).
