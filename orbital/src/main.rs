use orbital::{actions, automation, clipboard, config, hooks, overlay, trace, tray, triggers};

use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Instant;

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetClassNameW, GetCursorPos, GetSystemMetrics, GetWindowRect, GetWindowTextW,
    PeekMessageW, TranslateMessage, DispatchMessageW, MSG, PM_REMOVE, SM_CXSCREEN, SM_CYSCREEN,
    WM_QUIT, GA_ROOT,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--overlay") {
        let state_path = arg_value(&args, "--state").unwrap_or_default();
        let dismiss_path = arg_value(&args, "--dismiss").unwrap_or_default();
        let state = std::fs::read_to_string(&state_path)
            .ok()
            .and_then(|json| serde_json::from_str::<overlay::OverlayState>(&json).ok())
            .unwrap_or_default();
        let code = overlay::run_overlay(state, PathBuf::from(&dismiss_path));
        std::process::exit(code);
    }
    run_parent();
}

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn run_parent() {
    trace::log("parent started");
    let (mut settings, recovered) = config::load();
    if recovered {
        trace::log("settings recovered from corrupt file");
    }
    config::normalize(&mut settings);
    hooks::configure_hotkey(settings.hotkey_modifiers, settings.hotkey_virtual_key);

    let (event_tx, event_rx) = std::sync::mpsc::channel::<hooks::TriggerEvent>();
    hooks::set_event_sender(event_tx);
    match hooks::install() {
        Ok(()) => trace::log("hooks installed"),
        Err(e) => trace::log(format!("hook install failed: {e}")),
    }

    let tray_icon = match tray::build() {
        Ok(icon) => {
            trace::log("tray icon registered");
            Some(icon)
        }
        Err(e) => {
            trace::log(format!("tray icon failed: {e}"));
            None
        }
    };

    let pid = std::process::id();
    let state_path = std::env::temp_dir().join(format!("orbital-overlay-state-{pid}.json"));
    let dismiss_path = std::env::temp_dir().join(format!("orbital-overlay-dismiss-{pid}.flag"));

    let mut child: Option<Child> = None;
    let mut visible: Vec<usize> = Vec::new();
    let mut last_capture: Option<automation::CaptureResult> = None;
    let mut last_trigger = Instant::now().checked_sub(std::time::Duration::from_secs(1)).unwrap();
    let mut last_dismiss = last_trigger;
    let mut spawned_at = last_trigger;
    let mut quit = false;
    let mut show_from_tray = false;

    while !quit {
        if let Some(c) = child.as_mut() {
            match c.try_wait() {
                Ok(Some(status)) => {
                    let code = status.code().unwrap_or(0);
                    trace::log(format!("overlay exited: {code}"));
                    child = None;
                    if code >= 100 && code < 200 {
                        if let Some(index) = visible.get((code - 100) as usize).copied() {
                            if let Some(action) = settings.actions.get(index).cloned() {
                                execute(&action, last_capture.as_ref());
                            }
                        }
                        visible.clear();
                        last_dismiss = Instant::now();
                    }
                }
                Ok(None) => {}
                Err(e) => trace::log(format!("wait error: {e}")),
            }
        }

        let mut has_msg = false;
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None::<HWND>, 0, 0, PM_REMOVE) }.0 != 0 {
            has_msg = true;
            if msg.message == WM_QUIT {
                quit = true;
                break;
            }
            let _ = unsafe { TranslateMessage(&msg) };
            let _ = unsafe { DispatchMessageW(&msg) };
        }
        if !has_msg {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        while let Ok(event) = event_rx.try_recv() {
            match event {
                hooks::TriggerEvent::Escape
                | hooks::TriggerEvent::ClipboardShortcut
                | hooks::TriggerEvent::RightClickDown => {
                    dismiss(&dismiss_path, &mut last_dismiss, child.is_some());
                }
                hooks::TriggerEvent::MouseDown => {
                    if child.is_some() && spawned_at.elapsed().as_millis() > 300 {
                        let mut pos = POINT { x: 0, y: 0 };
                        let _ = unsafe { GetCursorPos(&mut pos) };
                        match overlay_rect() {
                            Some(rect) => {
                                if pos.x < rect.left
                                    || pos.x > rect.right
                                    || pos.y < rect.top
                                    || pos.y > rect.bottom
                                {
                                    dismiss(&dismiss_path, &mut last_dismiss, true);
                                }
                            }
                            None => dismiss(&dismiss_path, &mut last_dismiss, true),
                        }
                    }
                }
                hooks::TriggerEvent::DoubleClickIntermediate => {}
                event => handle_trigger(
                    event,
                    &settings,
                    &mut child,
                    &mut visible,
                    &mut last_capture,
                    &mut last_trigger,
                    &mut last_dismiss,
                    &mut spawned_at,
                    &state_path,
                    &dismiss_path,
                ),
            }
        }

        tray::pump(&mut quit, &mut show_from_tray);
        if show_from_tray {
            show_from_tray = false;
            let point = cursor_point();
            let capture = automation::capture();
            last_capture = capture;
            let decision = triggers::TriggerDecision::input_field(false);
            let actions = visible_actions(&settings, decision);
            if child.is_none() {
                child = spawn_overlay(&state_path, &dismiss_path, &actions, point);
                visible = actions.into_iter().map(|(i, _)| i).collect();
                spawned_at = Instant::now();
            }
        }
    }

    trace::log("parent exiting");
    hooks::uninstall();
    let _ = std::fs::remove_file(&state_path);
    let _ = std::fs::remove_file(&dismiss_path);
    drop(tray_icon);
}

#[allow(clippy::too_many_arguments)]
fn handle_trigger(
    event: hooks::TriggerEvent,
    settings: &config::AppSettings,
    child: &mut Option<Child>,
    visible: &mut Vec<usize>,
    last_capture: &mut Option<automation::CaptureResult>,
    last_trigger: &mut Instant,
    last_dismiss: &mut Instant,
    spawned_at: &mut Instant,
    state_path: &std::path::Path,
    dismiss_path: &std::path::Path,
) {
    if child.is_some() {
        return;
    }
    let enabled = match event {
        hooks::TriggerEvent::MouseUp => settings.enable_drag_trigger,
        hooks::TriggerEvent::DoubleClickRelease | hooks::TriggerEvent::TripleClickRelease => {
            settings.enable_double_click_trigger
        }
        hooks::TriggerEvent::LongPress => settings.enable_long_press_trigger,
        hooks::TriggerEvent::KeyboardSelection => settings.enable_keyboard_selection_trigger,
        hooks::TriggerEvent::CustomHotkey => true,
        _ => false,
    };
    if !enabled {
        return;
    }
    let now = Instant::now();
    if now.duration_since(*last_trigger).as_millis() < 80 {
        return;
    }
    *last_trigger = now;
    if now.duration_since(*last_dismiss).as_millis() < 150 {
        return;
    }

    std::thread::sleep(std::time::Duration::from_millis(200));
    let capture = match automation::capture() {
        Some(c) => c,
        None => {
            trace::log("capture failed");
            return;
        }
    };
    let point = cursor_point();
    let point_info = automation::point_element(point);
    let hwnd = unsafe { windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(POINT { x: point.0, y: point.1 }) };
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    let hwnd_class = class_of(hwnd);
    let root_class = class_of(root);
    let verification = capture.has_selection || automation::selection_bounds().is_some();
    let focused = Some(triggers::FocusInfo {
        control_type: automation::control_type_of(capture.control_type),
        writable: capture.is_editable,
        has_text_pattern: capture.has_selection || !capture.document_text.is_empty(),
        has_selection: capture.has_selection,
        bounds: capture.selection_rect.map(|r| (r.left, r.top, r.right, r.bottom)),
    });
    let decision = triggers::classify(
        &hwnd_class,
        &root_class,
        "",
        point,
        focused,
        point_info.map(|p| p.control_type),
        point_info.map(|p| p.writable).unwrap_or(false),
        point_info.map(|p| p.has_selection).unwrap_or(false),
        matches!(event, hooks::TriggerEvent::KeyboardSelection | hooks::TriggerEvent::CustomHotkey | hooks::TriggerEvent::LongPress),
        true,
        verification,
        point_info.and_then(|p| p.parent_control_type),
    );
    trace::log(format!(
        "trigger {event:?} decision={decision:?} selected={:?} document={:?} element={:?} class={:?}",
        capture.selected_text,
        capture.document_text,
        capture.element_name,
        capture.class_name
    ));
    if decision.case == triggers::TriggerCase::Unsupported {
        return;
    }
    let actions = visible_actions(settings, decision);
    if actions.is_empty() {
        return;
    }
    *last_capture = Some(capture);
    *child = spawn_overlay(state_path, dismiss_path, &actions, point);
    *visible = actions.into_iter().map(|(i, _)| i).collect();
    *spawned_at = Instant::now();
}

fn visible_actions(
    settings: &config::AppSettings,
    decision: triggers::TriggerDecision,
) -> Vec<(usize, config::ActionProfile)> {
    settings
        .actions
        .iter()
        .enumerate()
        .filter(|(_, action)| {
            actions::is_visible(action, decision.is_editable, decision.has_text, false)
        })
        .map(|(index, action)| (index, action.clone()))
        .collect()
}

fn spawn_overlay(
    state_path: &std::path::Path,
    dismiss_path: &std::path::Path,
    actions: &[(usize, config::ActionProfile)],
    point: (i32, i32),
) -> Option<Child> {
    let labels: Vec<String> = actions
        .iter()
        .map(|(_, a)| match a.display_mode {
            config::ButtonDisplayMode::TextOnly | config::ButtonDisplayMode::TextAndIcon => a.name.clone(),
            config::ButtonDisplayMode::IconOnly => a.icon.clone(),
        })
        .collect();
    let width = labels
        .iter()
        .map(|label| ((label.chars().count() * 7 + 20) as f32).max(44.0))
        .sum::<f32>()
        + 10.0 * (labels.len().saturating_sub(1) as f32)
        + 24.0;
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let width_i = width as i32;
    let x = (point.0 - width_i / 2).clamp(4, (screen_w - width_i - 4).max(4));
    let y = if point.1 - 56 >= 4 {
        point.1 - 56
    } else {
        (point.1 + 12).min(screen_h - 52)
    };
    let state = overlay::OverlayState {
        buttons: labels,
        x,
        y,
        width,
    };
    let _ = std::fs::remove_file(dismiss_path);
    let json = serde_json::to_string(&state).unwrap_or_default();
    if std::fs::write(state_path, json).is_err() {
        return None;
    }
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => return None,
    };
    Command::new(exe)
        .arg("--overlay")
        .arg("--state")
        .arg(state_path)
        .arg("--dismiss")
        .arg(dismiss_path)
        .spawn()
        .ok()
}

fn execute(action: &config::ActionProfile, capture: Option<&automation::CaptureResult>) {
    let selected = capture
        .map(|c| c.selected_text.as_str())
        .unwrap_or_default();
    let action_type = action.action_type();
    let ok = match action_type {
        actions::ActionType::DirectCopy => clipboard::copy_to_clipboard(selected),
        actions::ActionType::Cut => {
            clipboard::copy_to_clipboard(selected) && clipboard::send_vk(0x2E)
        }
        actions::ActionType::Paste => clipboard::paste(),
        actions::ActionType::SimulateKey => match actions::simulate_key_vk(&action.prompt_format) {
            Some(vk) => clipboard::send_vk(vk),
            None => false,
        },
        actions::ActionType::SelectAll => clipboard::select_all(),
        actions::ActionType::Browser => {
            clipboard::browser_search(selected);
            true
        }
        _ => {
            trace::log(format!("LLM action {} not available in phase 1", action.name));
            false
        }
    };
    trace::log(format!("executed {} ok={ok}", action.name));
}

fn dismiss(path: &std::path::Path, last_dismiss: &mut Instant, overlay_running: bool) {
    if !overlay_running {
        return;
    }
    let _ = std::fs::write(path, "1");
    *last_dismiss = Instant::now();
}

fn cursor_point() -> (i32, i32) {
    let mut point = POINT { x: 0, y: 0 };
    let _ = unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}

fn class_of(hwnd: HWND) -> String {
    if hwnd.0.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n as usize])
}

fn overlay_rect() -> Option<RECT> {
    let hwnd = unsafe {
        windows::Win32::UI::WindowsAndMessaging::FindWindowW(
            windows::core::PCWSTR::null(),
            windows::core::w!("Orbital action bar"),
        )
    }
    .ok()?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
    Some(rect)
}

#[allow(dead_code)]
fn window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n as usize])
}
