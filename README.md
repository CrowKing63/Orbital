# <img src="docs/assets/icon-concepts/icon3c-2-256.png" width="28" valign="middle"/> ToastBar

**A free, open-source alternative to Snipdo for Windows.**

ToastBar is a lightweight Windows tray app that pops up an AI-powered action bar whenever you select text, letting you translate, summarize, rewrite, search, or run any custom prompt in one click, right where you're working.

---

## How It Works

ToastBar watches your mouse and keyboard globally and shows a floating action bar above your cursor whenever text is selected.

| Trigger | How to activate |
|---------|----------------|
| **Mouse drag** | Click and drag to select text anywhere on screen. When you release the mouse button, ToastBar reads the selection and shows the action bar. |
| **Double-click** | Double-click a word in a text field. ToastBar detects the word selection and shows the action bar. |
| **Keyboard selection** | Select text with **Shift + arrow keys**, **Shift + Home/End/Page Up/Down**, or **Ctrl+A**. ToastBar shows the action bar when you release Shift. |
| **Custom hotkey** | Press your configured shortcut (set in Settings) to trigger the bar for whatever text is currently selected. |
| **Long press** | Hold the left mouse button (300 ms or more) without dragging in a text field. The action bar appears with clipboard/paste actions available. |

Click any action button to run it. Dismiss with **Esc**, a **right-click**, or clicking outside the bar.

The triggers can be toggled one by one in Settings. Actions are filtered at runtime: LLM actions stay hidden until an API key is saved, and write actions (Paste/Cut/etc.) only appear in editable controls.

---

## Why ToastBar?

[Snipdo](https://snipdo-app.com/) pioneered the idea of a floating toolbar on text selection, but it's **subscription-only**. ToastBar is the free, open-source answer:

| | ToastBar | Snipdo |
|---|---|---|
| Price | **Free** | Subscription |
| Source | **Open source** (MIT) | Closed |
| AI provider | **Any OpenAI-compatible API** | Proprietary |
| Custom prompts | **Unlimited** | Limited |
| Local models | **Yes** (Ollama, LM Studio) | No |
| Platform | Windows 10/11 | Windows |

---

## Features

- **Instant action bar** - select any text anywhere on Windows and get a floating pill menu above your cursor
- **Multiple trigger methods** - mouse drag, double-click, keyboard selection (Shift+arrows / Ctrl+A), long-press, or a custom hotkey
- **AI actions** - Replace, Copy to clipboard, or Popup with AI-generated results
- **Utility actions** - Copy, Cut, Paste, key simulation, and Google Search without any AI calls
- **Keyboard-friendly** - works with Shift+arrow key selection and Ctrl+A; Paste/Cut automatically hidden in read-only contexts
- **Bring your own model** - works with OpenAI, OpenRouter (including free models), Ollama, LM Studio, or any OpenAI-compatible endpoint
- **Custom prompts** - add, edit, and reorder AI actions with your own templates using `{text}` as a placeholder
- **Quick actions** - toggleable clipboard/utility buttons on the bar (Copy, Cut, Paste, Select All, Search, Simulate Key)
- **Action packs** - import/export your action sets as a single JSON file
- **Themes and locales** - Dark / Light / System (follows Windows) themes with a lavender accent, and a localized UI in 10 languages
- **Custom hotkey** - configure any key combination (e.g. Ctrl+Shift+Space) in Settings to trigger the bar on demand
- **Privacy** - API keys encrypted with Windows DPAPI; fully offline with local models (Ollama / LM Studio)
- **Self-updating installer** - startup checks for new releases and can apply them silently (no restart prompt, no UAC)
- **Windows-managed startup** - packaged builds use Windows' own startup app management instead of the registry Run key

---

## Demo

> Select text -> action bar appears above cursor -> click an action

![ToastBar Demo](docs/assets/i-missed-popclip-so-i-built-a-free-alternative-for-windows-v0-fnpifz13qpog1.gif)

---

## Getting Started

### Requirements

- Windows 10 or 11 (x64)

### Download

Grab the latest release from the [Releases](../../releases) page.

- **Installer**: Run `ToastBar-<version>-Setup.exe` - installs per-user to `%LocalAppData%\ToastBar` with an uninstaller. The app checks for new releases on startup and can update itself silently (no restart prompt, no UAC).
- **Portable**: Extract the zip and run `ToastBar.exe` directly - no installation required. Settings (`settings.json`) are stored in the same folder as the executable, so deleting the folder removes the app and all of its settings.

An experimental **MSIX** build is also produced on release CI (self-signed per run, not Microsoft-signed). It is uploaded as a workflow artifact, not a release asset - see [`docs/release-guide.md`](docs/release-guide.md).

### First-time Setup

1. Run `ToastBar.exe` - a tray icon appears in the bottom-right corner
2. Double-click the tray icon (or right-click -> **Settings**)
3. Choose your AI provider and enter your API key
4. Start selecting text anywhere on your desktop

#### Free option - no credit card required

Select **OpenRouter** as the provider and use `openrouter/free` as the model name. OpenRouter automatically routes to available free models at no cost.

---

## Configuration

### Providers

| Provider | Base URL | Notes |
|---|---|---|
| OpenAI | `https://api.openai.com/v1` | Requires paid key |
| OpenRouter | `https://openrouter.ai/api/v1` | Free tier available |
| Ollama (local) | `http://localhost:11434/v1` | No API key needed |
| LM Studio | `http://localhost:1234/v1` | No API key needed |
| Any other | custom URL | Must be OpenAI-compatible |

### Action Types

| Output Mode | Description |
|---|---|
| `Replace` | AI result overwrites your selected text (Ctrl+V) |
| `Copy` | AI result is copied to clipboard |
| `Popup` | AI result shown in a floating window with configurable auto-close or manual close |
| `DirectCopy` | Copies selected text as-is - no AI |
| `Cut` | Cuts selected text - no AI |
| `Paste` | Pastes clipboard at cursor - no AI |
| `Browser` | Opens Google Search with selected text - no AI |
| `SimulateKey` | Presses a key at the cursor - key name set in the Prompt field (see below) - no AI |
| `SelectAll` | Selects all text in the focused control (Ctrl+A), then re-shows the action bar so you can act on the full selection - no AI |

#### SimulateKey - supported key names

Set **Output** to `SimulateKey` and put one of the following key names in the **Prompt** field:

| Prompt value | Key pressed |
|---|---|
| `Enter` or `Return` | Enter |
| `Space` | Space bar |
| `Delete` | Delete |
| `Backspace` | Backspace |
| `Escape` or `Esc` | Escape |
| `Tab` | Tab |

**Example - press Enter after selecting text:**

```text
Name:   Confirm
Prompt: Enter
Output: SimulateKey
```

### Custom Prompt Example

```text
Name: Fix English
Prompt: Correct grammar and make the following text sound natural and professional: {text}
Output: Replace
```

---

## Building from Source

```bash
git clone https://github.com/CrowKing63/ToastBar.git
cd ToastBar
cargo build --release
./target/release/ToastBar.exe
```

**Requirements:** Rust toolchain, Windows 10/11 x64

The app is a single Rust binary (egui/Win32) with no .NET runtime dependency. Run tests with `cargo test`.

On machines where MSVC's `msvcrt.lib` is not on `LIB`, export the VS 18 library directories before building:

```
export LIB="<MSVC>/lib/x64;<MSVC>/lib/onecore/x64"
```

### Modes

The same executable switches mode by argument:

- no argument: parent process — tray icon, global hooks, trigger classifier and action executor
- `--overlay`: transparent action-bar child, state passed via `--state <json>`
- `--settings`: settings window child
- `--popup`: result popup child, state passed via `--state <json>`

Child exit code `100 + index` selects an action; `42` means quit the parent.

### Packaging

```
powershell -ExecutionPolicy Bypass -File scripts/Build-Installer.ps1
powershell -ExecutionPolicy Bypass -File scripts/Build-Portable.ps1
```

The installer output is `dist/ToastBar-<version>-Setup.exe`; the portable zip is `dist/ToastBar-<version>-Portable.zip` and contains a single `ToastBar.exe` inside an `ToastBar-<version>\` wrapper folder. Installed settings live in `%APPDATA%/ToastBar/settings.json`; the portable build stores them beside the exe.

On tagged releases the CI (`.github/workflows/release.yml`) also builds an experimental MSIX package as a workflow artifact (per-run self-signed certificate, 30-day retention) — it is not a release asset. See [`docs/release-guide.md`](docs/release-guide.md) for details.

### Verification scripts

- `tools/phase1_e2e.py`: synthetic SendInput against Notepad, asserts trigger→overlay→Copy. It injects global input; run it only when you are at the desktop and ready to watch.

See `docs/rust-rewrite-spec.md` for the full design, decisions and verified results.

---

## Security / Antivirus False Positives

ToastBar releases are currently **unsigned**. No code-signing certificate is applied to the binaries. Some antivirus heuristics flag unsigned executables as suspicious, even when the code is entirely benign. (The previous `Update.exe` false positive from the Velopack auto-updater no longer applies — updates now run through the standard Inno installer.)

### What you can do

- **Verify the source**: You can inspect the full source code of ToastBar in this repository. Releases are built automatically by [GitHub Actions](.github/workflows/release.yml) from this source with no manual steps.
- **Allow the file** in your antivirus if it is flagged, then re-run the installer.

### Long-term fix

Code signing requires purchasing an OV or EV certificate ($100-$500/yr). This is on the roadmap. Once signed, AV false positives should disappear entirely.

---

## Contributing

Pull requests are welcome. For major changes, please open an issue first.

Areas where contributions are especially appreciated:

- **More default actions** - practical prompt templates for common tasks
- **UI improvements** - accessibility, animations, DPI edge cases
- **Localization** - translations for the Settings UI
- **Packaging** - MSIX release pipeline, winget manifest, code signing

---

## License

[MIT](LICENSE)

---

## Acknowledgements

Inspired by [Snipdo](https://snipdo-app.com/), which showed that a floating text-action toolbar on Windows is genuinely useful and that the market needs a free, open alternative.
