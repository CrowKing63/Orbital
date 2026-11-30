# Rust overlay spike

Throwaway proof-of-concept for the Orbital Rust rewrite. Not production code and not wired into the C# app or CI.

## Build and run

```
cd samples/rust-overlay-spike
cargo build --release
target/release/orbital-spike.exe            # parent: tray + hooks + poll loop
target/release/orbital-spike.exe --overlay  # child: transparent egui pill
```

`target/` is ignored by the local `.gitignore`.

## End-to-end check

```
python tools/uia_e2e.py
```

Requires the release build. The harness drives real Notepad with synthetic `SendInput` events and asserts full-text and double-click-word capture through the hook → UIA path. See `docs/rust-rewrite-spec.md` (§8.6) for the verified output.

## What this spike demonstrates

- WH_MOUSE_LL / WH_KEYBOARD_LL hooks installed in Rust, events delivered through a channel to a `PeekMessageW` poll loop.
- tray-icon context menu; exit code carries intent back to the parent.
- A transparent, always-on-top egui pill with a DPI-scaled rounded window region: clicks outside the pill pass through to the window beneath.
- Lavender (`#C4B5FD`) accent used for this spike only; the shipped WPF/web accent remains `#60A5FA`.

See `docs/rust-rewrite-spec.md` (§5.6 and §8.5) for the verified recipe and go/no-go status.
