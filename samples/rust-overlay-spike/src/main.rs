mod hooks;
mod overlay;
mod tray;
mod trace;
mod uia;

use std::env;
use std::process::Child;

fn main() {
    let args: Vec<String> = env::args().collect();
    let is_overlay = args.iter().any(|a| a == "--overlay");

    if is_overlay {
        trace::log("overlay started");
        overlay::run_overlay();
        return;
    }

    run_parent();
}

fn run_parent() {
    trace::log("parent started");

    let (event_tx, event_rx) = std::sync::mpsc::channel::<hooks::TriggerEvent>();
    hooks::set_event_sender(event_tx);

    if let Err(e) = hooks::install() {
        trace::log(format!("hook install failed: {e}"));
    } else {
        trace::log("hooks installed");
    }

    let _ = trace::init_file();

    let tray_icon = match tray::build() {
        Ok(t) => {
            trace::log("tray icon registered");
            Some(t)
        }
        Err(e) => {
            trace::log(format!("tray icon failed: {e}"));
            None
        }
    };

    let mut child: Option<Child> = None;
    let mut quit = false;
    let mut show_overlay = false;

    while !quit {
        if let Some(c) = child.as_mut() {
            match c.try_wait() {
                Ok(Some(status)) => {
                    trace::log(format!("overlay child exited: {status}"));
                    child = None;
                }
                Ok(None) => {}
                Err(e) => trace::log(format!("wait error: {e}")),
            }
        }

        let mut has_msg = false;
        let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        while unsafe {
            windows::Win32::UI::WindowsAndMessaging::PeekMessageW(
                &mut msg,
                None::<windows::Win32::Foundation::HWND>,
                0,
                0,
                windows::Win32::UI::WindowsAndMessaging::PM_REMOVE,
            ).0 != 0
        } {
            has_msg = true;
            let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::TranslateMessage(&msg) };
            let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::DispatchMessageW(&msg) };
        }
        if !has_msg {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        while let Ok(ev) = event_rx.try_recv() {
            trace::log(format!("trigger: {ev:?}"));
            if matches!(ev, hooks::TriggerEvent::DoubleClickRelease | hooks::TriggerEvent::TripleClickRelease | hooks::TriggerEvent::LongPress | hooks::TriggerEvent::KeyboardSelection) {
                std::thread::sleep(std::time::Duration::from_millis(200));
                let capture = uia::capture();
                match capture {
                    Some(c) => trace::log(format!(
                        "capture: type={} name={:?} class={:?} selected={:?} document={:?} value={:?} rect={:?}",
                        c.control_type,
                        truncate(&c.focused_element_name, 60),
                        truncate(&c.focused_class, 60),
                        truncate(&c.selected_text, 120),
                        truncate(&c.document_text, 120),
                        truncate(&c.value_text, 120),
                        c.union_rect,
                    )),
                    None => trace::log("capture: failed or no selection"),
                }
                show_overlay = true;
            } else if matches!(ev, hooks::TriggerEvent::Escape) {
                trace::log("escape ignored (spike)");
            } else if matches!(ev, hooks::TriggerEvent::DoubleClickIntermediate) {
            } else if matches!(ev, hooks::TriggerEvent::ClipboardShortcut) {
                trace::log("clipboard shortcut detected (spike, unhandled)");
            } else if matches!(ev, hooks::TriggerEvent::MouseUp) {
                trace::log("mouse-up detected (spike, unhandled)");
            }
        }

        tray::pump(&mut quit, &mut show_overlay);

        if show_overlay {
            show_overlay = false;
            if child.is_some() {
                trace::log("overlay already running; ignoring");
            } else {
                child = spawn_overlay();
            }
        }
    }

    trace::log("parent exiting");
    hooks::uninstall();
    drop(tray_icon);
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        out.push_str("...");
    }
    out
}

fn spawn_overlay() -> Option<Child> {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            trace::log(format!("spawn failed: no exe path: {e}"));
            return None;
        }
    };
    trace::log("spawning overlay child");
    match std::process::Command::new(&exe)
        .arg("--overlay")
        .spawn()
    {
        Ok(child) => Some(child),
        Err(e) => {
            trace::log(format!("spawn failed: {e}"));
            None
        }
    }
}
