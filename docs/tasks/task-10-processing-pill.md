# Task 10 — Processing pill during AI processing

**Status**: IMPLEMENTED (awaiting user manual verification)
**Complexity**: Medium — one new overlay-like child, parent main-loop changes
**Model**: Small OK

**Context**: when an AI action is triggered, the action bar pill closes immediately and
the LLM call runs in a background thread. The user sees nothing until the result popup
appears (or nothing at all if the LLM fails — `apply_llm_result` logs and returns
silently). The gap between "click" and "result" is the biggest source of "is it alive?"
confusion.

**Goal**: show a small "Processing…" pill where the action bar was, swap it for the
result popup on success, and show an error popup on failure.

## Decisions

D1 — **Separate processing pill, not a kept-open action bar.** `--processing` child
(own state file, own dismiss path), spawned in `execute()` exactly where the overlay
child would have been running. Keeps the overlay path untouched.

D2 — **Pill hides only via dismiss flag / Esc / outside-click (parent-written flag).**
Dismissing does NOT cancel the LLM call (it's a blocking reqwest in a detached thread —
cancel support is out of scope). The result still arrives and the popup still opens,
replacing whatever happened to the pill.

D3 — **Failure shows an error popup.** `PopupState` gains `error: Option<String>`.
When set: title = "Error", body = error text, no clipboard-copy of a fake result
(Copy button still copies the error text so the user can paste it into a bug report).
Expired sound: success path plays `Action` sound only when the outcome is Ok; the
failure path plays nothing.

D4 — **Spawn the popup only after the pill has exited.** `execute()` spawns the pill;
the `llm_rx` drain loop writes the pill's dismiss flag, waits for the pill child to
exit (bounded poll, cap ~500 ms), then spawns the popup. Prevents the popup appearing
on top of a lingering pill.

D5 — **Pill style** matches the action bar family: frosted `pal.card_bg` fill, 1.5 px
`pal.border` stroke (Inside), fully rounded pill, soft accent glow, no buttons.
Content: rotating dot spinner + localized "Processing…" label (locale is passed
parent-side by the parent via the state file — the child stays locale-agnostic, same
pattern as overlay buttons).

D6 — **Pill placement** = same rect/placeholder as the overlay pill at the time of the
button click (physical overlay rect converted to logical with the anchor DPI). It
sits where the action bar was; the result popup then takes over the same area.

D7 — **No new settings knob.** The processing pill always shows for LLM actions.

## Implementation

- `src/processing.rs` (new): `ProcessingState { x, y, width, height, text, theme }`,
  `run_processing(state, dismiss_path)` — egui child, same window setup as the overlay
  (no border, NOACTIVATE, toolwindow, rounded region, glow), repaint every ~100 ms,
  spinner animated via `request_repaint_after(50ms)`.
- `src/main.rs`:
  - `main()` arg parse: `--processing` mode (read state, run, exit with 0).
  - `execute()`: in the LLM branch, write `toastbar-processing-state-<pid>.json` + spawn
    `--processing` with a new `toastbar-processing-dismiss-<pid>.flag`; store the child
    in the caller. `execute` currently returns one `bool`; extend the signature/struct
    to also yield the pill child (or take `&mut Option<Child>`).
  - `llm_rx` drain loop: on outcome → write pill dismiss flag if pill is still running,
    bounded wait for it to exit, then `apply_llm_result` (success path unchanged) or
    `show_error_popup` (failure path). Play `Action` sound only on success.
  - Mouse-down/Esc dismiss paths: also write the pill dismiss flag when the pill is
    running (in addition to/instead of the overlay flag — overlay is gone by then).
  - Main loop `try_wait`: reap the pill child (like `popup_child`).
- `src/popup.rs`: `PopupState.error: Option<String>` (serde default None). Render
  error mode: title text "Error" in `pal.error`-ish color (use `PopupPalette` — check
  what is available; fall back to the title fg), keep Copy/Close footer buttons
  (Copy copies the error text). Size logic unchanged.
- i18n: `Str_Processing` in all 10 locale files (e.g. en "Processing…", ko "처리 중…").
  Locale is resolved parent-side from `settings.language` and written into the
  processing state file, so the child only renders what it receives.
- `src/lib.rs`: add `pub mod processing;`.

## Verification

- `cargo check --all-targets` + `cargo test`.
- `python tools/check_comments.py`.
- Build `target/debug/ToastBar.exe`; ask the user to verify manually: click an AI
  action on a selection, see the pill, wait for the popup; force a failure (bad API
  key or URL) and confirm the error popup appears (and success sound is NOT played
  on failure).
