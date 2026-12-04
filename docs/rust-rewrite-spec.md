# ToastBar Rust Rewrite Spec

Status: Implementation complete (Phases 0–3), manual desktop verification done (2026-11-30), post-fix re-verification done (2026-12-01). The legacy C#/WPF source has been removed; CI and release packaging build the Rust crate at the repository root.

## 1. Why Rewrite (Rationale)

- Single self-contained exe, no .NET 8 runtime dependency — faster install, smaller footprint, no runtime/AV-scanning surface.
- Memory safety for a process that installs global hooks (WH_MOUSE_LL / WH_KEYBOARD_LL) and does background work — Rust catches classes of bugs (use-after-free, data races) that WPF event handlers hide.
- Native-feeling overlay + settings window without a webview (if pure-native option chosen).
- Same release/packaging story (installer + portable zip) that the C# build already proves works.

Non-goals:
- Not a rewrite of the installer/CI pipeline semantics beyond version bump and build commands (Inno Setup stays).
- Not a change of the trigger UX or action semantics — feature parity first, improvements after.
- Not a change of the settings.json schema (keeps migration clean).

## 2. Current System Inventory (what the Rust build must reproduce)

### Interaction surface (README + code)
- Tray app (WinForms NotifyIcon), tooltip, context menu (Settings / Restart / Exit), double-click → Settings.
- Floating transparent topmost pill bar above cursor, rounded pill with drop shadow, buttons for actions.
- Dismissal: Esc, right-click outside, clicking outside, clipboard shortcut, deactivation (100 ms delay).
- Windows 11-inspired Fluent-style themes (Light/Dark) + system accent color integration (DwmGetColorizationColor).
- Result popup (floating window) with auto-close countdown and placement modes (BottomRight / NearCursor / NearSelection / NearActionBar), clamped to work area.
- Subtle sound on popup/action (generated sine-wave WAV in-memory).
- Windows 11 backdrop on standard app windows (MainWindow/Settings/Edit dialog) with graceful fallback.

### Triggers (SystemHookManager + App.xaml.cs)
- Custom global mouse hook (WH_MOUSE_LL) for: drag-end, double-click release, triple-click release, long-press (300 ms), Esc, clipboard shortcut, custom hotkey (modifiers + VK).
- Keyboard hook (WH_KEYBOARD_LL) for: Shift+arrow/Home/End/PgUp/PgDn, Ctrl+A, Esc, Ctrl+C/X/V (dismiss), custom hotkey, and Shift-release → keyboard selection trigger.
- State machine: click chain count (1→2→3), triple-click suppression, double-click timing via GetDoubleClickTime(), drag threshold 8 px, 80 ms trigger debounce, 150 ms dismiss suppression.
- A `TOASTBAR_EXTRA_INFO` (0x4F524254) marker passed to SendInput so the app's own keystrokes are ignored by its hooks.

### Selection detection (App.xaml.cs ClassifyTrigger)
- Window/process classification: exclude Shell_TrayWnd / Progman / WorkerW / DirectUIHWND / SysListView32 / etc.
- UI Automation: focused element + point-based element, control type Edit/ComboBox/Document/Pane/Text+Group logic, cached TextPattern/ValuePattern checks.
- Special cases: browser classes (Chrome/Mozilla) → outside-selection path; clipboard-fallback editor processes/classes (notepad++, emeditor, sublime_text) → treat as editable.
- Verification of outside selection via focused element selection or a temporary Copy→clipboard→restore.

### Actions (ActionExecutorService)
- LLM actions (requires OpenAI-compatible API): Replace (overwrite selection via clipboard fallback — UIA has no Replace method; see §5.4), Copy (AI result to clipboard), Popup (floating result window).
- Non-LLM actions: DirectCopy, Cut, Paste, Browser (Google search URL), Delete, SimulateKey (Enter/Space/Delete/Backspace/Escape/Tab), SelectAll (Ctrl+A then re-show bar).
- Prompt template: `{text}` placeholder, optional system prompt when CleanOutput is set.
- OpenAi-compatible request: model, messages, max_tokens=2048, 60 s timeout, response parsing.

### Settings (SettingsManager + SettingsWindow + ActionEditDialog)
- JSON settings file; portable mode (same folder as exe) vs installed mode (%APPDATA%/ToastBar/settings.json); corrupt-file recovery (move to .corrupt.bak, reset, alert).
- API key encrypted with Windows DPAPI (ProtectedData, CurrentUser scope) stored as base64.
- Run-at-startup registry toggle (HKCU Run\ToastBar).
- Actions list: add/edit/delete/reorder/export/import (JSON action packs), presets, validation, duplicate-name rejection.
- Theme (Dark/Light/System), language (10 locales), sound toggle, 4 trigger toggles, hotkey (modifiers + VK), popup placement mode + auto-close settings.
- Provider presets: OpenAI, OpenRouter, custom URL + model list.

### Update check
- On startup, poll GitHub releases; if newer (tag vX.Y.Z), download installer to temp, show balloon tip, offer silent restart.

### Localization
- 10 locales: en, ko, ja, zh, es, fr, de, pt, ru, it — XAML resource dictionaries, currently ~150 keys each.

### Tests (Orbit.Tests, xunit)
- SettingsManagerTests (normalization, load/save, import/export), ActionExecutorServiceTests, ActionGatingTests (button gating), ClipboardFallbackEditorTests, PopupPlacementCalculatorTests, UpdateCheckerTests.

## 3. Stack Decision (recommendation, decision points flagged)

Deliverable: single Windows x64 exe, no runtime.

### UI framework candidates

| Option | Pros | Cons |
|---|---|---|
| **egui (eframe)** — recommendation for overlay + tray, mixed with a native settings window if needed | Small binary, fast startup, transparent topmost windows, immediate rendering, no webview | Fluent-style settings window requires manual drawing; data binding absent; font/DPI polish work |
| **Tauri v2** (Rust core + HTML/CSS/JS webview) | Pretty settings UI with CSS, localization via i18n, WebView2 ships with Win11 | Binary larger, webview startup cost, transparent overlay + global hooks still native → still need egui/Win32 for the overlay; two frameworks |
| **winit + raw Win32 (windows crate)** | Most native, lightest overlay, full control | Settings window rebuilt from scratch, lots of boilerplate, slowest to get polished |

**Decision (2026-11-30):** egui throughout (Path A). Every window — overlay pill, settings, edit action dialog, result popup — renders in egui on winit/eframe with a single stack. Tray is native (`tray-icon` + `PeekMessageW` polling loop, per the uimideul recipe). No webview, no dual stack. This also matches the uimideul reference: child processes for settings/popup, each running its own eframe on its own main thread.

Alternatives evaluated: Slint (1.x stable, .slint DSL, accesskit) rejected — GPL/royalty-free/commercial license incompatible with ToastBar's MIT license; Iced (0.x, experimental README, no accesskit), Dioxus (0.x, desktop renders via webview, experimental), GPUI (pre-1.0, little documentation), Tauri 2 (stable but forces webview dependency + dual presentation stack).

### Library mapping (Path A, pure native/egui)

| C# (current) | Rust |
|---|---|
| WPF + WinForms | egui (overlay/tray) + Win32 via `windows` crate |
| System.Windows.Automation (UIA) | `windows` crate UIAutomationClient interfaces |
| Newtonsoft.Json | `serde` + `serde_json` |
| System.Security.Cryptography.ProtectedData | `windows` crate `CryptProtectData` DPAPI |
| HttpClient | `reqwest` (rustls) |
| WinForms NotifyIcon | `tray-icon` + `muda` |
| System.Media.SoundPlayer + generated WAV | `rodio` (decode a generated WAV) or generate PCM + play via `cpal`; same 820/1100 Hz sine pattern |
| Registry (HKCU Run) | `windows` crate registry |
| Dispatcher / task queue | `tokio` + `std::sync::mpsc` channels; UI updates via egui event loop |
| XAML resource dictionaries | Embedded JSON/YAML strings per locale + CSS-ish theme struct |
| WPF Resource / ResourceDictionary | Embedded `include_str!` assets + theme struct |
| xunit | `cargo test` (unit), `assert_cmd`/`insta` for golden files |

### Packaging
- `cargo build --release` → single .exe; installer/portable zip unchanged semantically; Inno Setup `.iss` adapted to the new exe name.
- CI: keep GitHub Actions workflow (version tag → build → installer → zip), switch .NET step to Rust.

## 4. Architecture (module layout)

Suggested Cargo workspace (single crate is acceptable for v1; split later):

```
  src/
    main.rs            # entry, hook install, tray, egui loop
    config.rs          # settings.json load/save/normalize, portable vs installed
    actions.rs         # ActionProfile, ActionType, presets, import/export
    hooks.rs           # WH_MOUSE_LL / WH_KEYBOARD_LL, state machine
    triggers.rs        # TriggerDecision classifier, suppression/debounce
    automation.rs      # UI Automation: selection read, bounds, focus
    clipboard.rs       # SendInput, clipboard backup/restore, copy/cut/paste
    llm.rs             # OpenAI-compatible client, request/parse, errors
    overlay.rs         # transparent pill window, button layout, placement
    settings.rs        # settings window logic (egui, child process per uimideul recipe)
    popup.rs           # result tooltip window + placement calculator
    sounds.rs          # WAV generation + playback
    themes.rs          # Light/Dark palettes, system accent (DwmGetColorizationColor)
    i18n.rs            # locale loading (JSON), string lookup
    updates.rs         # GitHub release check, installer download, silent restart
    tray.rs            # tray icon, context menu, balloon tip
    win32.rs           # shared FFI declarations
    util/
      version.rs       # version comparison (semver-ish, same semantics)
      dpapi.rs         # DPAPI protect/unprotect
tests/
  unit_tests.rs        # logic tests, port current xunit tests
assets/
  themes/{dark,light}.json
  strings/{en,ko,ja,zh,es,fr,de,pt,ru,it}.json
  icons/*.ico
```

Core principle: **all decision logic must be testable without a real desktop**. Keep the trigger state machine, selection classifier inputs (hwnd class lists, click timing, drag threshold), popup placement, version compare, settings normalization, prompt building and button gating in pure Rust functions with no Win32 calls. The desktop layer is a thin shell around these.

## 5. Detailed Component Spec

### 5.1 Hooks (hooks.rs)

Decision (2026-11-30): global hooks stay. Double-click in text field, Ctrl+A, Shift+arrows keyboard selection, drag/long-press triggers all require WH_MOUSE_LL/WH_KEYBOARD_LL — RegisterHotKey alone cannot detect release-after-drag or Shift+arrow selection. All trigger types share the hook-based path; no RegisterHotKey redesign is planned.

- Register `WH_MOUSE_LL` + `WH_KEYBOARD_LL` in `main.rs` via `windows::Win32::UI::WindowsAndMessaging::SetWindowsHookEx` with callback function pointer kept alive in a static.
- SendInput markers: TOASTBAR_EXTRA_INFO = 0x4F524254 must be passed to SendInput for all app-initiated keystrokes so the keyboard hook ignores them.
- State (current hook state machine):
  - Click chain: within GetDoubleClickTime() and within SM_CXDOUBLECLK/SM_CYDOUBLECLK and inside client area → chain++ (max 3); else reset to 1. 2 → double-click (no long-press timer). 3 → triple-click.
  - Triple-click suppression: while triple-click is down, the dismissal handler must ignore mouse-down (existing code).
  - Long-press: timer 300 ms after button-down (if not continuation); on press, flag `long_pressed=true` if cursor still within 8 px of down pos. On release: triple → triple-click release; double → double-click release; long-pressed (no drag) → long-press; dragged → mouse-up trigger.
  - Keyboard: Shift/Control tracked; navigation keys (0x25–0x28, 0x21–0x22, 0x23–0x24) + Ctrl+A set pending keyboard selection; Shift-release fires keyboard trigger; Ctrl/X/V fires clipboard dismiss; Esc fires escape; custom hotkey fires hotkey when modifier state matches (0x02=Ctrl, 0x01=Alt, 0x04=Shift + GetAsyncKeyState for alt).
- debounce: ignore triggers within 80 ms (trigger attempt) and 150 ms (post-dismiss suppression).

### 5.2 Trigger classifier (triggers.rs)

Pure function:

```rust
fn classify(hwnd_class: &str, root_class: &str, process_name: &str,
            point: (i32, i32), focused_el: Option<FocusInfo>,
            control_type: Option<ControlType>,
            text_selection_present: bool, is_browser: bool,
            is_clipboard_fallback_editor: bool, selection_intent: bool,
            is_keyboard: bool) -> TriggerDecision
```

- Exclude list (shell windows/controls) → Unsupported.
- Focused-element check (editable ControlType + writable via ValuePattern/TextPattern).
- Else point-based cached query: ControlType Edit/ComboBox → InputField(hasText); Document → writable? InputField(hasText) : OutsideSelection; Pane with TextPattern → InputField(hasText); parent Edit/Document logic; Text+Group → outside.
- Else: browser class → OutsideSelectionOrUnsupported(verify via UIA/clipboard); clipboard-fallback editor → InputField(true); else Unsupported.
- NOTE: the current C# code is wrapped in `try/catch { return Unsupported }`. The Rust port must propagate errors explicitly rather than returning Unsupported silently — log, then return Unsupported.

### 5.3 Clipboard & key simulation (clipboard.rs)

- Backup clipboard data → clear → SendInput Ctrl+C/Ctrl+V → poll up to 200 ms for text → read → restore backup.
- All SendInput calls tagged with TOASTBAR_EXTRA_INFO to avoid self-triggering the hook.
- Copy/cut/paste/delete/simulate-key/select-all/delete paths must preserve clipboard contents (backup/restore), same as today.
- SimulateKey: Enter/Return→0x0D, Space→0x20, Delete→0x2E, Backspace→0x08, Escape/Esc→0x1B, Tab→0x09.

### 5.4 UI Automation (automation.rs)

- Get focused element via `GetFocusedElement`; check Edit/ComboBox/Document/Pane/Text.
- Cached property queries (ControlType, IsKeyboardFocusable, ValuePattern, TextPattern) — same logic as `CacheRequest`.
- Selection read: `TextPattern.GetSelection()`, compare endpoints, `GetText(-1)`; bounding rectangles for popup placement (BoundingRectangles over selection ranges).
- Selection fallback: if focused element has no pattern, try parent or FindFirst Text control.
- Replace selection: `IUIAutomationTextRange` has **no** Replace method (verified against the Win32 SDK; the .NET UIAutomationClient `TextPatternRange` likewise exposes none). Do not call it. The sole replace path is clipboard-paste over the selection: backup clipboard → SetClipboardData(result) → SendInput Ctrl+V (tagged with TOASTBAR_EXTRA_INFO) → restore backup. `ValuePattern.SetValue` replaces the whole field value and is not equivalent, so it is not used for selection replace.
- **Biggest risk:** rust-windows UIAutomationClient bindings are less mature than .NET's wrapper. Must prototype in the first phase and verify against the real desktop.

### 5.5 Action executor (llm.rs + actions.rs)

- Prompt = `PromptFormat.replace("{text}", selectedText)`.
- CleanOutput → prepend system prompt "Return only the processed result. Do not include any explanation, preamble, commentary, or extra text."
- Request: `{ model, system?, messages: [{role, content}], max_tokens: 2048 }`; headers: `Authorization: Bearer <key>`; `HTTP-Referer`, `X-Title: ToastBar`.
- Timeout: 60 s; error mapping: timeout → "Request timed out after 60s"; network error; HTTP status + body error message (json `error.message` or truncated body).
- Response: `choices[0].message.content` (string), or error.
- Replace → clipboard fallback (see §5.4); Copy → clipboard; Popup → result tooltip window (placement per anchors).
- DirectCopy → clipboard; Cut → clipboard + Delete; Paste → simulated Ctrl+V; Delete → SimulateKey Delete; SimulateKey → key name → SendInput; Browser → Google search URL (Process.Start shell); SelectAll → Ctrl+A (with 100 ms delay) then re-show bar after 150 ms.

### 5.6 Overlay bar (overlay.rs)

- Transparent, topmost, ShowActivated=False, SizeToContent, no taskbar, no resize.
- Pill: rounded border radius 22, background `#D9303030` / border `#7060A5FA`, drop shadow blur 18 opacity 0.45.
- Buttons: height 36, min-width 44, horizontal layout, icon+text (or text/icon only), Segoe MDL2 Assets icon font (or Segoe UI Emoji for emoji); hover/pressed states; divider between groups (1 px wide, `#447080FF`).
- Button gating: requires-write actions (Paste/Cut/SimulateKey/Replace) hidden when `!isEditable`; actions with `IsSelectionRequired` hidden when `!hasText`; developer notes: keep gating table in `actions.rs` (purer, testable).
- Placement: above cursor (cursorX - width/2, cursorY - height - 8); clamp to work area (+4 margin); flip below if above is off-screen; DPI scaling via `CompositionTarget`-equivalent (Win32 `GetDpiForWindow` / `TransformFromDevice`).

**Spike-verified overlay recipe (2026-11-30).** The `--overlay` child in `ToastBar-spike` reproduced the pill successfully; port these details rather than re-deriving them:

- Window: `ViewportBuilder` with `with_decorations(false)`, `with_transparent(true)`, `with_always_on_top()`, `with_resizable(false)`, `with_inner_size(404, 48)`; `clear_color` = `[0,0,0,0]`. Set `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` and `DwmExtendFrameIntoClientArea` with all margins `-1` (kills the native shadow so only the painted glow remains).
- Rounded hit region: `CreateRoundRectRgn` + `SetWindowRgn` applied from `App::ui` each frame. **Use physical pixels** — multiply logical size and radius by `GetDpiForWindow(hwnd)/96` (verified at 144 DPI → 1.5). Using logical values leaves an unpainted transparent rectangle that still swallows clicks. Verified with `WindowFromPoint`: pill centre resolves to the overlay; rounded corners resolve to the window beneath.
- Pill paint: 404×48 logical rect, radius 22, fill `from_rgba_premultiplied(0x30,0x30,0x30,0xD9)`, shadow `Shadow { blur: 18, spread: 0, color: #C4B5FD alpha 0x73 }`.
- Border: `Color32::from_rgba_unmultiplied_const(0xC4,0xB5,0xFD,0xE0)`; stroke the rect **inset by 2 px** with width 2.5 and `StrokeKind::Inside`. `StrokeKind::Middle` loses its outer half to the window region and makes the bottom edge look thinner. Do not pass non-premultiplied RGB to `from_rgba_premultiplied` — it renders washed out.
- Buttons: 36 px tall, min 44 px wide, radius 16, font 11, gap 10; dividers 1×18 px. Lavender `#C4B5FD` is the **spike-only** accent override for the Rust experiment; the WPF/web tokens stay `#60A5FA`.

### 5.7 Popup (popup.rs)

- Result window: transparent, topmost-ish, rounded pill, auto-close timer (default 20 s, seconds configurable), close button, copy button, position per `PopupPlacementMode` (BottomRight / NearCursor / NearSelection / NearActionBar) with clamp-to-work-area.
- Placement (PopupPlacementCalculator port): NearCursor = cursor+12px; BottomRight = work-area corner -20px; NearActionBar = action bar bottom +10; NearSelection = above selection (or below if off-screen), clamped +4px margins.
- Selection bounds: from UIA selection `GetBoundingRectangles()` min/max.

### 5.8 Settings window (settings.rs)

- Whole layout, provider combo (OpenAI/OpenRouter/Custom), API key field, model field, theme radio (Dark/Light/System), language dropdown, startup checkbox, sound checkbox, 4 trigger toggles, hotkey capture (modifier combo + VK, display + clear), popup placement mode, auto-close enable/seconds, actions list (add/edit/delete/move up/move down, export/import JSON pack, presets menu), version display, update-available link, GitHub link.
- Redesigned 2026-12-01: card sections with 10 px rounded corners and 14 px inner margin, lavender accent pill buttons, theme-aware widget styling (6 px radius, subtler strokes, tinted text edit bg), right-aligned footer with status line, title row with version and GitHub/exit buttons, full-width inputs, hover-text tooltips on action controls.
- DPAPI-managed API key; "API key configured" state; rebuild executor after save.
- Validation: empty name rejected; import validation (required name, valid ResultAction, no duplicates within file); No-op merge mode.
- Behavior parity: display mode (TextAndIcon/TextOnly/IconOnly) per action, CleanOutput checkbox, RequiresSelection checkbox.

### 4.1 Multi-process architecture (uimideul recipe)

Parent process: tray icon + global hooks + polling loop. Overlay pill, settings window, edit-action dialog, and result tooltip are each **child processes** (`std::process::Command::new(current_exe).arg("--settings").spawn()` style), each running its own egui instance on its own main thread. The parent reacquires config (and re-registers hooks) when a child exits. Settings flow is exit code, not IPC — e.g. exit code 42 = "quit app", exit 0 = "closed". Dynamic tray events (`TrayIconEvent::receiver().try_recv()`) and menu events are polled via `PeekMessageW` + 10 ms sleep, not a blocking `GetMessageW` — the tray-icon channel is mpsc and a blocked pump never processes clicks.

### 5.9 Tray (tray.rs)

- NotifyIcon equivalent (tray-icon/muda): tooltip text, context menu (Settings, [Restart (vX.Y.Z)], Exit), balloon tip on update, double-click → Settings.
- Theme-aware tray icon (light/dark).
- Restart flow: on update offer → write temp flag (toastbar-update-restart.flag) → start setup silently (/VERYSILENT /SUPPRESSMSGBOXES) → exit app; on plain restart → start exe → exit.

### 5.10 Sounds (sounds.rs)

- Sine wave WAV: 44100 Hz, 16-bit mono, duration 35 ms (popup) / 55 ms (action), frequency 820 / 1100 Hz, decayRate 55 / 45, volume 0.13 / 0.15; envelop envelope exp(-t*decay); write WAV in memory; play via rodio/cpal.

### 5.11 Themes + accent (themes.rs)

- Light/Dark palettes (dark values as in `Themes/Dark.xaml`, light mirror).
- DwmGetColorizationColor → system accent → blended 35% toward white; set AccentVi/AccentCy/AccentBrush resources; Listen to UserPreferenceChanged (color-category) → reload.

### 5.12 Localization (i18n.rs)

- JSON files: `strings/<locale>.json`, same key set as current Strings.*.xaml (~150 keys).
- Fallback: missing key → English → missing key returned raw.
- Language set from settings; applied at app start and on change.

### 5.13 Update check (updates.rs)

- GET https://api.github.com/repos/CrowKing63/ToastBar/releases/latest
- If prerelease → skip; parse tag_name (trim v), compare semver (current = assembly version string like "0.5.3"); find asset `ToastBar-<version>-Setup.exe`; download to %TEMP%; store pending; balloon tip (8 s).
- Silent restart via Installer process; Inno Setup handles the rest.

## 6. Data Model (settings.json, keep compatible)

```json
{
  "EncryptedApiKey": "<base64 DPAPI blob>",
  "ApiBaseUrl": "https://api.openai.com/v1",
  "ModelName": "gpt-4o-mini",
  "RunAtStartup": false,
  "Theme": "Dark",         // Dark | Light | System
  "Language": "en",
  "Actions": [
    {
      "Name": "Copy",
      "Icon": "\uE8C8",
      "PromptFormat": "",
      "ResultAction": "DirectCopy",  // Replace|Copy|Popup|Browser|DirectCopy|Cut|Paste|SimulateKey|SelectAll
      "RequiresSelection": true,
      "DisplayMode": "TextAndIcon",
      "CleanOutput": false
    }
  ],
  "HotkeyModifiers": 0,
  "HotkeyVirtualKey": 0,
  "EnableDragTrigger": true,
  "EnableDoubleClickTrigger": true,
  "EnableLongPressTrigger": true,
  "EnableKeyboardSelectionTrigger": true,
  "SoundEnabled": true,
  "PopupPlacement": "BottomRight",
  "PopupAutoCloseEnabled": true,
  "PopupAutoCloseSeconds": 20
}
```

Defaults: same as `CreateDefaultSettings` (Copy/Cut/Paste/SelectAll/Translate/Summarize/Polish/Search).

Normalization: `PopupAutoCloseSeconds < 1` → 20.

Validation on import: Name required; ResultAction required + parseable; no duplicates within file (case-insensitive); import merges or replaces per flag; saves to disk.

## 7. Testing Strategy (port current tests)

Port-equivalent test plan:

- `PopupPlacementCalculator` → unit tests: each placement mode, clamping, near-selection / action-bar fallbacks.
- `UpdateChecker` → version comparison, FindSetupAssetUrl matching, prerelease skip.
- `SettingsManager` → normalization (auto-close), load corrupted → .corrupt.bak + recover, import validation errors, merge vs replace.
- `ActionGatingTests` → visibility matrix (Paste/Cut/SimulateKey/Replace gated by isEditable; all selection actions gated by hasText).
- `ActionExecutorService` → no-LLM actions: DirectCopy/Cut/Paste/SimulateKey/Browser dispatch logic (mock SendInput/clipboard).
- `ClipboardFallbackEditorTests` → process/class/root-class classification.
- Hook state machine → pure functions: chain counting, threshold, double/triple detection (drive synthetic events).

No real-desktop UI automation tests (same as current tests).

## 8. Phases / Roadmap

**Phase 0 — Spike (gate the rewrite).** Prototype:
- Install WH_MOUSE_LL hook + receive events in Rust with callback kept alive.
- egui transparent topmost pill window rendering.
- UIAutomationClient prototype: focused element, Edit/Document classification, GetSelection.
- SendInput + TOASTBAR_EXTRA_INFO pattern.
- Tray icon + context menu.
- WPF→native equivalent verification.
- Output: go/no-go decision for the Rust rewrite.

**Phase 1 — Core loop.** Hooks + classifier + overlay bar + actions that don't need LLM (Copy/Cut/Paste/Browser/DirectCopy/Delete/SelectAll/SimulateKey). No settings window yet (hardcoded defaults) — this alone proves the whole pipeline.

**Phase 2 — Settings + LLM.** Settings window (egui child process, uimideul multi-process recipe), DPAPI key storage, LLM client (Replace/Copy/Popup), popup window + placement, sounds, themes + accent, localization, hotkey capture.

**Phase 3 — Packaging + cutover.** Update check, installer, portable zip, self-contained build (portable mode), legacy settings migration, feature-parity check.

Phase 0 is a **hard gate** — do not start Phase 1 until the spike confirms hooks + overlay + UIA + tray in Rust.

## 9. Risks / Open Questions

1. **UI Automation in Rust** — least mature path; verify in Phase 0. If blocked, alternative: keep the UIA layer out of the Rust rewrite — render bar + hooks in Rust, drive UIA via a tiny C# helper (or PowerShell) for selection read only. Decide in Spike.
2. **Transparent pill + rounded corners + drop shadow** — egui support vs zeroed-out alpha. Verify in Spike.
3. **Global hooks + callback lifetime** — must keep the function pointer alive; deadlock/leak checks in Spike.
4. **Self-contained exe vs runtime** — `cargo build --release` works on Windows 10/11 with no runtime.
5. **DPAPI** — straightforward via `CryptProtectData`; verify on clean machine.
6. **Sound** — rodio vs `PlaySound` behavior; verify in Spike.
7. **Settings window** — egui decided; size/scope of the form (add/edit action dialog, list, hotkey capture) must be scoped in Phase 2 before implementation.
8. **Brand/scope** — Rust rewrite of tray icon colors, themes, i18n — keep parity or explicitly extend? Decide in spec review before Phase 3.
9. **Installer** — Inno Setup compiles on Windows CI; keep it.

## 10. Out of Scope / Nice-to-Have

- MSIX packaging, winget manifest, code signing (existing items — keep).
- Windows 7 support (not a target).
- Localization beyond 10 locales (keep, add others later).

## 8.5 Phase 0 — Spike Results (2026-11-30)

Spike source at `samples/rust-overlay-spike/` (single-file parent + egui overlay child). Build from that folder with `cargo build --release`; `target/` is ignored locally.

**Verified**
- **WH_MOUSE_LL + WH_KEYBOARD_LL hooks install and fire** — `hooks.rs` installs both hooks via `SetWindowsHookEx`; parent process stays alive and receives events through `send_trigger` channel that the poll loop drains via `PeekMessageW`. Logged: `hooks installed`.
- **Tray icon + context menu** — `tray-icon` crate builds a 32×32 purple pill icon programmatically (transparent background, lavender disk), registers via `TrayIconBuilder`; menu events (Show Overlay / Quit) received through `MenuEvent::receiver()`. Logged: `tray icon registered`.
- **egui transparent topmost overlay child process** — `--overlay` subcommand spawns eframe with `ViewportBuilder` (decorations off, transparent, always-on-top). Logged: `overlay started`; process stays alive.
- **UIAutomationClient — real-window text extraction verified** — `GetFocusedElement()` → `TextPattern.GetSelection()` → `GetText(-1)` extracts the exact selected text; `CurrentName` / `CurrentClassName` / `CurrentControlType` typed property methods avoid raw `VARIANT` decoding; `ValuePattern.CurrentValue` covers elements whose selection is empty. See §8.6.

**Known gaps / open items**
- ~~Full text extraction from UIA was blocked on raw `VARIANT` decoding.~~ **Resolved (2026-11-30):** use typed `IUIAutomationElement` property methods (`CurrentName`, `CurrentClassName`, `CurrentControlType`) and `IUIAutomationTextRange::GetText(-1)`; no manual `VARIANT` parsing needed.
- ~~Real UIA selection flow not verified against a real editor.~~ **Resolved (2026-11-30):** synthetic Ctrl+A and double-click in Notepad produced the exact full-document text (`ToastBar UIA spike proof text`) and the exact word (`ToastBar`).
- egui `Frame` uses `corner_radius` in egui 0.37 (`CornerRadius::same`), not `Rounding`.
- ~~Overlay is still a minimal skeleton — button layout, colors, drop shadows, rounded pill visual are not yet styled.~~ **Resolved (2026-11-30):** the overlay now renders the full pill — rounded region with click-through at the corners, lavender glow/border/dividers, 36 px buttons. See §5.6.
- `SendInput` + `TOASTBAR_EXTRA_INFO` marker path not yet verified (stuck on `CLIPBOARD_SHORTCUT_EXTRA_INFO` check).
- ~~No clicking/keyboard simulation against a real window.~~ **Resolved (2026-11-30):** synthetic `SendInput` mouse/keyboard events reached the real editor and the global hooks; see §8.6.

**Go/no-go gate**: **Green (2026-11-30)** — hooks, overlay, tray, UIA text extraction and real-window trigger→capture were verified end to end (§8.6). Phase 1 can start. Carry over the unverified `TOASTBAR_EXTRA_INFO` SendInput marker and clipboard backup/restore into Phase 1; those belong to the action-executor work, not the gate.

## 8.6 Real-window end-to-end verification (2026-11-30)

Harness: `samples/rust-overlay-spike/tools/uia_e2e.py` (stdlib Python + `SendInput`, synthetic input against real Notepad). Run after `cargo build --release` in the spike folder: `python tools/uia_e2e.py`. It aborts instead of injecting input if the test Notepad is not foreground. Last run: **8/8 PASS**, repeated 3/3 runs after the 200 ms UIA delay fix.

Verified chain: clipboard paste into Notepad → Ctrl+A → `KeyboardSelection` hook event → `capture()` reads `ControlType.Document` (50030), class `RichEditD2DPT`, `TextPattern` selection = `ToastBar UIA spike proof text` and document range = the same string → synthetic double-click on the word `ToastBar` → `DoubleClickIntermediate` + `DoubleClickRelease` → `capture()` reads selection = `ToastBar`.

Bugs found and fixed during the test:
- Mouse-up cleared `chain_count`, so consecutive clicks could never reach chain 2/3. The chain now resets only on mouse-down when the click is outside the time/position window. A/B verified with TapKey stopped: reintroducing the reset makes the double-click trigger disappear (6/8), removing it restores the trigger (8/8).
- UIA selection updates asynchronously after mouse-up; the spike waits 200 ms before reading selection (60 ms was flaky: 1 in 4 runs lost the word selection). Phase 1 should keep a delay with headroom and tune it against the C# app's 80 ms debounce.
- A topmost overlay spawned at the cursor can swallow the next double-click. The harness moves the cursor away from the target word before triggering the overlay; the production overlay must not steal clicks from the editor.
- When `TextPattern` selection is empty, `ValuePattern.CurrentValue` still returns the editor contents; this is the fallback for controls without a usable selection.

## 11. Decision Log (append as decisions are made)

- (2026-11-30) Global hooks: **stay** — text-field double-click, Ctrl+A, Shift+arrow keyboard selection all require WH_MOUSE_LL/WH_KEYBOARD_LL; RegisterHotKey alone cannot carry these. All trigger types share the hook-based path.
- (2026-11-30) UI framework path: **egui throughout (Path A)** — MIT-licensed, no webview, single stack, uimideul-proven recipes for overlay pill, tray, child-process settings. Slint rejected (GPL/commercial license vs ToastBar MIT); Iced/Dioxus/GPUI rejected (0.x, unproven for transparent overlay, little docs); Tauri rejected (adds webview dependency + dual stack).
- (2026-11-30) Spike overlay accent: **lavender `#C4B5FD`** (user preference) overrides the WPF/web `#60A5FA` for the Rust spike only; do not change the shipped WPF/website tokens under this decision.
- (2026-11-30) Overlay window shape: clip with a DPI-scaled `SetWindowRgn` rounded region so there is no rectangular click-catching layer around the pill; draw the border inside the region (`StrokeKind::Inside`, inset 2 px) so all four edges render at equal weight.
- (2026-11-30) UIA property access: use typed `IUIAutomationElement` methods (`CurrentName`, `CurrentClassName`, `CurrentControlType`) instead of decoding `VARIANT` from `GetCurrentPropertyValue`; read selected text with `GetText(-1)` and fall back to `ValuePattern.CurrentValue` when the selection is empty.
- (2026-11-30) Click-chain state: keep `chain_count` across mouse-up so consecutive clicks can reach 2 and 3; reset it on mouse-down only when the click falls outside the double-click time/position window.
- (2026-11-30) Phase 0 gate: **green** after the real Notepad end-to-end run (§8.6); proceed to Phase 1 with the SendInput marker and clipboard backup/restore as explicit Phase 1 work items.
- (2026-11-30) Replace path: **amended** — the spec's `TextPatternRange.Replace(text, false)` was incorrect. Verified against the Win32 SDK: `IUIAutomationTextRange` exposes no Replace; `IUIAutomationTextEditPattern` is IME composition-only. Replace = clipboard fallback (backup → Paste → restore), the only real path. `ValuePattern.SetValue` is field-wide replace, not equivalent, not used.
- (2026-11-30) windows crate: **stay at 0.62.2** (already latest; no new `IUIAutomationTextRange` replacement API).

## 12. Implementation status (2026-11-30)

Phase 0 (spike), Phase 1 (core loop), Phase 2 (settings/LLM/popup/i18n/themes/sounds) and Phase 3 (updates/packaging) are implemented in the repository root. Each phase is a separate commit. `cargo build --release` and `cargo test` pass (22 tests).

Phase 3 packaging details:
- `scripts/Build-Installer.ps1` builds the Rust exe and feeds `publish/installer/` to the unchanged Inno Setup script; `scripts/Build-Portable.ps1` builds with `--features portable` and zips only `ToastBar.exe`.
- `.github/workflows/release.yml` now uses `dtolnay/rust-toolchain@stable`, rewrites the version in `Cargo.toml` from the tag, and keeps the same release asset names.
- Legacy `%APPDATA%/Orbit` → `%APPDATA%/ToastBar` migration is implemented in `config::load`; portable settings live beside the exe via the `portable` feature.
- Update check uses the GitHub latest-release API, skips prereleases, compares semver, downloads `ToastBar-<version>-Setup.exe` to `%TEMP%`, updates the tray tooltip, and the tray "Restart (update)" item writes `%TEMP%/toastbar-update-restart.flag` before a silent installer run.

Known deviations from the original spec:
- `tray-icon` 0.26 has no balloon-tip API; an update is announced through the tray tooltip and menu instead of a balloon.
- The LLM client uses `reqwest` blocking inside a worker thread rather than `tokio`; behavior is equivalent for the single-request flow.
- The shipped WPF/website accent remains `#60A5FA`; the overlay keeps the spike's lavender `#C4B5FD`.
- Real-desktop verification: **verified 2026-11-30**, post-fix re-verification **completed 2026-12-01** covering the four follow-up fixes (`296fae0` DPI-aware overlay positioning, `1f380e9` cursor + UIA point spawn gating, `e5976fd` per-monitor DPI placement + static CRT portable build, `fe05b6d` browser title-bar zone exclusion). Empty text field (Notepad) and browser search bar (Edge/Chrome) double-click → pill shows, Esc/outside click disconnects, actions execute. Hermes chat input box not supported (focused `Edit` reported with cursor far outside `bounds`); this is an accepted gap, not a regression. Remaining manual-verification items: tray click paths, settings form (post-redesign 2026-12-01), LLM call with a real key, installer run.
