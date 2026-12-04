# ToastBar Settings — Visual Rationale & Component Inventory

## 1. Visual Direction Rationale

**ToastBar** is a background Windows desktop AI text assistant surfaced on demand via an overlay and result popup. Its Settings window is designed as a **calm, native-feeling Windows utility** rather than a marketing web page:

- **Tonal Layering + Hairline Borders:** Deep graphite neutrals (`#11131B` base, `#191B23` pinned chrome, `#1D1F27` section cards, `#0C0E16` inputs) avoid pure-black halation in Dark mode, while crisp cool-slate surfaces (`#FAF8FF` base, `#FFFFFF` inputs) keep Light mode airy and high-contrast. `1px` hairline borders (`outline-variant`) define card and input edges without heavy drop shadows or glassmorphism blur.
- **Cobalt Primary & Warm Amber Capture Cue:** Cobalt Blue (`#2563EB` container / `#B4C5FF` dark / `#004AC6` light) anchors primary actions (`Save`), active switches, and focus rings. Warm Amber (`tertiary-container`) is reserved for the active **hotkey capture state** (`"Press a key…"`), giving immediate visual distinction from standard buttons.
- **Pill-Accented Geometry:** Section cards (`12px` radius) and form inputs (`6px` radius) stay structured and compact, while action buttons, switches, segmented theme selectors, and status badges (`set`) use `9999px` pill geometry for unmistakable clickability.
- **Typography & Localization (i18n) Scaling:** **DM Sans** leads headings, **Geist** handles UI labels/controls with high x-height legibility, and **Geist Mono** (`tabular-nums`) renders URLs, models, hotkeys, prompt templates, and seconds badges. All label tracks (`150px` at 700px, `136px` at 560px) allow natural multi-line wrapping with `min-w-0` on fluid controls—never `truncate` or `whitespace-nowrap`—so German and Russian translations (+35–50% expansion) never clip horizontally at `560×620`.

---

## 2. Component Inventory & State Variants

| Component | Usage in ToastBar Settings | State Variants |
| :--- | :--- | :--- |
| **Window Shell** | 3-zone vertical flex (`700×860` default, `560×620` min) | Pinned `<header>`, scrollable `<main>` (`overflow-y-auto`), pinned `<footer>` |
| **Section Card** | 5 fixed sections (`API → Appearance → General → Result Popup → Actions`) | Default outlined tonal container (`12px` radius, `1px` hairline border) |
| **Text / URL / Password Input** | Base URL, Model, API key, New action, Action name, Prompt format, Pack path | `default`, `focus` (`primary` 1px ring), `filled`, `error` (`error` border + `aria-invalid`), `password + "set" pill` |
| **Segmented Control** | Appearance → Theme (`Dark` / `Light` / `System`) | `selected` (`primary-container` pill), `unselected`, `hover`, `focus-visible` (live-applies without Save) |
| **Select Dropdown** | Language (10 native-script options), Result Popup Position (4), Result Action (9) | `default`, `focus`, `open` |
| **Toggle Switch** | Run at startup, Sound effects, 4 Popup triggers, Auto-close, 2 compact Action flags (`Sel`, `Clean`) | `off` (muted track + left thumb), `on` (`primary-container` + right thumb), `focus-visible` |
| **Hotkey Capture Button** | General → Hotkey capture + Clear | `idle` (`Ctrl + Shift + O`), `capturing` (`"Press a key…"` in `tertiary-container` + ring; `Esc` cancels), `cleared` |
| **Range Slider** | Result Popup → Close delay (`1–120s` + `tabular-nums` badge) | `enabled` (active accent track + `cursor-pointer`), `disabled` (`opacity-40`, muted track, `cursor-not-allowed` when Auto-close is off) |
| **Action Row** | Actions list item (icon cell, name, result-action, 2 compact toggles, move up/down, delete, indented Prompt) | `first` (Move-up `disabled` at `opacity-35`), `middle` (both enabled), `last` (Move-down `disabled` at `opacity-35`), `delete` (`error-container` danger icon) |
| **Pill Buttons** | `Save` (Primary), `Cancel` / `Exit` / `Add` / `Clear` / `Export` / `Import-*` (Secondary), `GitHub` (Ghost) | `default`, `hover`, `active`, `focus-visible`, `disabled` (`opacity-35` / `40`, `cursor-not-allowed`) |
| **Footer Status Area** | Live feedback region | `idle` (`Ready`), `success` (auto-clears after 4s), `error` (`error-container` banner, persists until resolved) |
