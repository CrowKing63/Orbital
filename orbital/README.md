# Orbital (Rust)

Single Windows x64 executable replacing the WPF/WinForms tray app. The legacy C# source remains in the repository root for reference; release CI builds this crate.

## Build and test

```
cd orbital
cargo build --release
cargo test
```

On machines where MSVC's `msvcrt.lib` is not on `LIB`, export the VS 18 library directories before building:

```
export LIB="<MSVC>/lib/x64;<MSVC>/lib/onecore/x64"
```

The binary is `orbital/target/release/Orbital.exe`.

## Modes

The same executable switches mode by argument:

- no argument: parent process — tray icon, global hooks, trigger classifier and action executor
- `--overlay`: transparent action-bar child, state passed via `--state <json>`
- `--settings`: settings window child
- `--popup`: result popup child, state passed via `--state <json>`

Child exit code `100 + index` selects an action; `42` means quit the parent.

## Packaging

```
powershell -ExecutionPolicy Bypass -File scripts/Build-Installer.ps1
powershell -ExecutionPolicy Bypass -File scripts/Build-Portable.ps1
```

The installer output is `dist/Orbital-<version>-Setup.exe`; the portable zip is `dist/Orbital-<version>-Portable.zip` and contains only `Orbital.exe`. Installed settings live in `%APPDATA%/Orbital/settings.json`; the portable build stores them beside the exe.

## Verification scripts

- `tools/phase1_e2e.py`: synthetic SendInput against Notepad, asserts trigger→overlay→Copy. It injects global input; run it only when you are at the desktop and ready to watch.
- `samples/rust-overlay-spike/tools/uia_e2e.py`: Phase 0 spike UIA end-to-end harness.

See `docs/rust-rewrite-spec.md` for the full design, decisions and verified results.
