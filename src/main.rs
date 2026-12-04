#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use toastbar::{
    actions, automation, clipboard, config, dpapi, hooks, i18n, llm, overlay, popup, processing,
    settings, sounds, trace, tray, triggers, updates,
};

use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Instant;

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetAncestor, GetClassNameW, GetCursorPos, GetWindowRect,
    PeekMessageW, TranslateMessage, MSG, PM_REMOVE, WM_QUIT, GA_ROOT,
    CURSORINFO, CURSOR_SHOWING, GetCursorInfo, IDC_IBEAM, IDC_ARROW, LoadCursorW,
};

struct LlmOutcome {
    action_index: usize,
    text: Result<String, String>,
    capture: Option<automation::CaptureResult>,
    anchor: (i32, i32, i32, i32),
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--overlay") {
        let state = read_state::<overlay::OverlayState>(&args, "--state");
        let dismiss = arg_value(&args, "--dismiss").unwrap_or_default();
        let code = overlay::run_overlay(state, PathBuf::from(dismiss));
        std::process::exit(code);
    }
    if args.iter().any(|a| a == "--settings") {
        let code = settings::run();
        std::process::exit(code);
    }
    if args.iter().any(|a| a == "--popup") {
        if let Some(state) = read_state_optional::<popup::PopupState>(&args, "--state") {
            popup::run(state);
        }
        return;
    }
    if args.iter().any(|a| a == "--processing") {
        let state = read_state::<processing::ProcessingState>(&args, "--state");
        let dismiss = arg_value(&args, "--dismiss").unwrap_or_default();
        processing::run_processing(state, PathBuf::from(dismiss));
        std::process::exit(0);
    }
    run_parent();
}

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn read_state<T: serde::de::DeserializeOwned + Default>(args: &[String], name: &str) -> T {
    read_state_optional(args, name).unwrap_or_default()
}

fn read_state_optional<T: serde::de::DeserializeOwned>(args: &[String], name: &str) -> Option<T> {
    let path = arg_value(args, name)?;
    let json = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&json).ok()
}

fn run_parent() {
    trace::log("parent started");
    let (mut settings, recovered) = config::load();
    if recovered {
        trace::log("settings recovered from corrupt file");
    }
    config::normalize(&mut settings);
    hooks::configure_hotkey(settings.hotkey_modifiers, settings.hotkey_virtual_key);

    let settings_path = config::config_path();
    let mut last_settings_mtime = std::fs::metadata(&settings_path)
        .and_then(|m| m.modified())
        .ok();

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
    let state_path = std::env::temp_dir().join(format!("toastbar-overlay-state-{pid}.json"));
    let dismiss_path = std::env::temp_dir().join(format!("toastbar-overlay-dismiss-{pid}.flag"));
    let popup_state_path = std::env::temp_dir().join(format!("toastbar-popup-state-{pid}.json"));
    let processing_state_path = std::env::temp_dir().join(format!("toastbar-processing-state-{pid}.json"));
    let processing_dismiss_path = std::env::temp_dir().join(format!("toastbar-processing-dismiss-{pid}.flag"));
    let (llm_tx, llm_rx) = std::sync::mpsc::channel::<LlmOutcome>();
    let (update_tx, update_rx) = std::sync::mpsc::channel::<Option<updates::PendingUpdate>>();
    std::thread::spawn(move || {
        let _ = update_tx.send(updates::check(env!("CARGO_PKG_VERSION")));
    });

    let mut pending_update: Option<updates::PendingUpdate> = None;
    let mut child: Option<Child> = None;
    let mut settings_child: Option<Child> = None;
    let mut popup_child: Option<Child> = None;
    let mut processing_child: Option<Child> = None;
    let mut visible: Vec<usize> = Vec::new();
    let mut last_capture: Option<automation::CaptureResult> = None;
    let mut last_trigger = Instant::now().checked_sub(std::time::Duration::from_secs(1)).unwrap();
    let mut last_dismiss = last_trigger;
    let mut spawned_at = last_trigger;
    let mut quit = false;
    let mut show_settings = false;
    let mut apply_update = false;
    let mut restart_plain = false;

    while !quit {
        if let Ok(result) = update_rx.try_recv() {
            if let Some(update) = result {
                trace::log(format!("update available: {}", update.version));
                if let Some(icon) = tray_icon.as_ref() {
                    let _ = icon.set_tooltip(Some(format!("ToastBar - update v{}", update.version)));
                }
                pending_update = Some(update);
            }
        }
        if let Some(c) = child.as_mut() {
            if let Ok(Some(status)) = c.try_wait() {
                let code = status.code().unwrap_or(0);
                trace::log(format!("overlay exited: {code}"));
                child = None;
                if code >= 100 && code < 200 {
                    let effective = config::effective_actions(&settings);
                    if let Some(index) = visible.get((code - 100) as usize).copied() {
                        if let Some(action) = effective.get(index).cloned() {
                            let point = cursor_point();
                            let anchor = overlay_rect()
                                .map(|r| (r.left, r.top, r.right, r.bottom))
                                .unwrap_or((point.0, point.1 - 56, point.0 + 400, point.1));
                            let used_llm = execute(
                                &action,
                                last_capture.as_ref(),
                                &settings,
                                &llm_tx,
                                index,
                                point,
                                anchor,
                                &processing_state_path,
                                &processing_dismiss_path,
                                &mut processing_child,
                            );
                            if !used_llm && settings.sound_enabled {
                                sounds::play(sounds::SoundKind::Action);
                            }
                        }
                    }
                    visible.clear();
                    last_dismiss = Instant::now();
                }
            }
        }

        if let Some(stamp) = last_settings_mtime {
            if let Ok(meta) = std::fs::metadata(&settings_path) {
                if let Ok(mt) = meta.modified() {
                    if mt != stamp {
                        last_settings_mtime = Some(mt);
                        let (loaded, recovered) = config::load();
                        if recovered {
                            trace::log("settings recovered");
                        }
                        settings = loaded;
                        hooks::configure_hotkey(
                            settings.hotkey_modifiers,
                            settings.hotkey_virtual_key,
                        );
                        trace::log("settings reloaded");
                    }
                }
            }
        }

        if let Some(c) = settings_child.as_mut() {
            if let Ok(Some(_)) = c.try_wait() {
                settings_child = None;
                let (loaded, recovered) = config::load();
                if recovered {
                    trace::log("settings recovered");
                }
                settings = loaded;
                hooks::configure_hotkey(settings.hotkey_modifiers, settings.hotkey_virtual_key);
                trace::log("settings reloaded");
            }
        }

        if let Some(c) = popup_child.as_mut() {
            if let Ok(Some(_)) = c.try_wait() {
                popup_child = None;
            }
        }
        if let Some(c) = processing_child.as_mut() {
            if let Ok(Some(_)) = c.try_wait() {
                processing_child = None;
            }
        }

        while let Ok(outcome) = llm_rx.try_recv() {
            let ok = outcome.text.is_ok();
            retire_processing_pill(&mut processing_child, &processing_dismiss_path);
            if ok {
                apply_llm_result(outcome, &settings, &popup_state_path, &mut popup_child);
                if settings.sound_enabled {
                    sounds::play(sounds::SoundKind::Action);
                }
            } else {
                show_error_popup(outcome, &settings, &popup_state_path, &mut popup_child);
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
            trace::log(format!("hook event: {event:?}"));
            match event {
                hooks::TriggerEvent::Escape
                | hooks::TriggerEvent::ClipboardShortcut
                | hooks::TriggerEvent::RightClickDown => {
                    trace::log(format!("dismiss path: {event:?} child_present={}", child.is_some()));
                    dismiss(&dismiss_path, &mut last_dismiss, child.is_some());
                    dismiss_processing_pill(&mut processing_child, &processing_dismiss_path);
                }
                hooks::TriggerEvent::MouseDown => {
                    let spawned_ms = spawned_at.elapsed().as_millis();
                    let since_trigger_ms = Instant::now().duration_since(last_trigger).as_millis();
                    trace::log(format!(
                        "mousedown dismiss gate: child_present={} spawned_ms={spawned_ms} since_last_trigger_ms={since_trigger_ms}",
                        child.is_some(),
                    ));
                    if child.is_some()
                        && spawned_ms > 300
                        && since_trigger_ms >= 600
                    {
                        dismiss_processing_pill(&mut processing_child, &processing_dismiss_path);
                        let mut pos = POINT { x: 0, y: 0 };
                        let _ = unsafe { GetCursorPos(&mut pos) };
                        match overlay_rect() {
                            Some(rect) => {
                                trace::log(format!("mousedown dismiss: cursor={pos:?} overlay_rect={rect:?}"));
                                if pos.x < rect.left
                                    || pos.x > rect.right
                                    || pos.y < rect.top
                                    || pos.y > rect.bottom
                                {
                                    trace::log("mousedown dismiss: cursor outside rect");
                                    dismiss(&dismiss_path, &mut last_dismiss, true);
                                }
                            }
                            None => {
                                trace::log("mousedown dismiss: overlay rect not found");
                                dismiss(&dismiss_path, &mut last_dismiss, true);
                            }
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

        tray::pump(&mut quit, &mut show_settings, &mut restart_plain, &mut apply_update);
        if restart_plain {
            restart_plain = false;
            if let Ok(exe) = std::env::current_exe() {
                let _ = Command::new(exe).spawn();
            }
            quit = true;
        }
        if apply_update {
            apply_update = false;
            if let Some(update) = pending_update.take() {
                if updates::apply(&update) {
                    quit = true;
                }
            }
        }
        if show_settings {
            show_settings = false;
            if settings_child.is_none() {
                settings_child = spawn_child("--settings", &[]);
            }
        }
    }

    trace::log("parent exiting");
    if let Some(mut c) = settings_child.take() {
        if let Err(e) = c.kill() {
            trace::log(format!("settings child terminate failed: {e}"));
        }
        if let Err(e) = c.wait() {
            trace::log(format!("settings child wait failed: {e}"));
        }
    }
    hooks::uninstall();
    let _ = std::fs::remove_file(&state_path);
    let _ = std::fs::remove_file(&dismiss_path);
    let _ = std::fs::remove_file(&popup_state_path);
    drop(tray_icon);
}

fn cursor_is_text_ish() -> (bool, String) {
    let mut info = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    if let Err(e) = unsafe { GetCursorInfo(&mut info) } {
        trace::log(format!("cursor gate: GetCursorInfo failed: {e}"));
        return (false, format!("getcursorinfo_failed: {e}"));
    }
    let showing = (info.flags.0 & CURSOR_SHOWING.0) == CURSOR_SHOWING.0;
    let ibeam = unsafe { LoadCursorW(None, IDC_IBEAM) }.ok();
    let arrow = unsafe { LoadCursorW(None, IDC_ARROW) }.ok();
    let mut text_ish = false;
    if showing {
        text_ish = ibeam.as_ref().map(|i| i == &info.hCursor).unwrap_or(false)
            || arrow.as_ref().map(|i| i == &info.hCursor).unwrap_or(false);
    }
    let log = format!(
        "cursor={:?} showing={} ib_match={} arrow_match={}",
        info.hCursor,
        showing,
        showing && ibeam.as_ref().map(|i| i == &info.hCursor).unwrap_or(false),
        showing && arrow.as_ref().map(|i| i == &info.hCursor).unwrap_or(false),
    );
    trace::log(format!("cursor gate: {log}"));
    (text_ish, log)
}

fn point_is_text_target(p: Option<automation::PointElement>) -> bool {
    match p {
        Some(p) => match p.control_type {
            triggers::ControlType::Edit
            | triggers::ControlType::ComboBox
            | triggers::ControlType::Document
            | triggers::ControlType::Text => true,
            triggers::ControlType::Pane => p.has_selection || p.has_text_pattern,
            _ => {
                p.writable
                    || p.has_selection
                    || p.has_text_pattern
                    || matches!(
                        p.parent_control_type,
                        Some(triggers::ControlType::Edit | triggers::ControlType::Document)
                    )
            }
        },
        None => false,
    }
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
    trace::log(format!("trigger enter: event={event:?} child_present={}", child.is_some()));
    if child.is_some() {
        trace::log("trigger bail: overlay already running");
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
    trace::log(format!("trigger settings gate: event={event:?} enabled={enabled}"));
    if !enabled {
        return;
    }
    let now = Instant::now();
    let since_last = now.duration_since(*last_trigger).as_millis();
    trace::log(format!("trigger debounce: since_last_trigger_ms={since_last}"));
    if since_last < 80 {
        trace::log("trigger bail: debounced (<80ms since last trigger)");
        return;
    }
    *last_trigger = now;
    let since_dismiss = now.duration_since(*last_dismiss).as_millis();
    trace::log(format!("trigger suppression: since_last_dismiss_ms={since_dismiss}"));
    if since_dismiss < 150 {
        trace::log("trigger bail: suppressed (<150ms since last dismiss)");
        return;
    }
    if matches!(event,
        hooks::TriggerEvent::MouseUp
        | hooks::TriggerEvent::DoubleClickRelease
        | hooks::TriggerEvent::TripleClickRelease
        | hooks::TriggerEvent::LongPress
        | hooks::TriggerEvent::KeyboardSelection
        | hooks::TriggerEvent::CustomHotkey)
    {
        trace::log(format!("cursor gate enter: event={event:?} point={:?}", cursor_point()));
        let (is_text, detail) = cursor_is_text_ish();
        trace::log(format!("cursor gate decision: event={event:?} is_text={is_text} ({detail})"));
        if !is_text {
            trace::log(format!("cursor gate bail: event={event:?} cursor is not arrow/I-beam — likely not a text field"));
            return;
        }
    }

    std::thread::sleep(std::time::Duration::from_millis(200));
    let capture = match automation::capture() {
        Some(c) => c,
        None => {
            trace::log("capture failed: automation::capture() returned None");
            return;
        }
    };
    trace::log(format!(
        "capture: element={:?} class={:?} ctrl={} selected={:?} doc_len={} value_len={} selection_rect={:?} writable={} has_selection={}",
        capture.element_name,
        capture.class_name,
        capture.control_type,
        capture.selected_text,
        capture.document_text.len(),
        capture.value_text.len(),
        capture.selection_rect,
        capture.is_editable,
        capture.has_selection,
    ));
    let raw_point = cursor_point();
    trace::log(format!("trigger point={raw_point:?}"));
    let point_info = automation::point_element(raw_point);
    trace::log(format!("point_element: {point_info:?}"));
    if matches!(event,
        hooks::TriggerEvent::MouseUp
        | hooks::TriggerEvent::DoubleClickRelease
        | hooks::TriggerEvent::TripleClickRelease
        | hooks::TriggerEvent::LongPress
        | hooks::TriggerEvent::KeyboardSelection
        | hooks::TriggerEvent::CustomHotkey)
        && !point_is_text_target(point_info)
    {
        trace::log(format!("point gate bail: cursor is not over a text-like target ({:?})", point_info));
        return;
    }
    let hwnd = unsafe { windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(POINT { x: raw_point.0, y: raw_point.1 }) };
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    trace::log(format!("hwnd_null={} root_null={} hwnd_class={:?} root_class={:?}", hwnd.0.is_null(), root.0.is_null(), class_of(hwnd), class_of(root)));
    let selection_bounds = automation::selection_bounds();
    let verification = capture.has_selection || selection_bounds.is_some();
    trace::log(format!("verification: has_selection={} selection_bounds={selection_bounds:?} => verification={}", capture.has_selection, verification));
    let focused_rect = automation::focused_element_rect();
    trace::log(format!("focused_element_rect={focused_rect:?}"));
    let selection_rect = capture.selection_rect.map(|r| (r.left, r.top, r.right, r.bottom));
    let bounds = selection_rect.or_else(|| focused_rect.map(|r| (r.left, r.top, r.right, r.bottom)));
    trace::log(format!("bounds fallback: selection_rect={selection_rect:?} focused_rect={focused_rect:?} -> bounds={bounds:?}"));
    let focused = Some(triggers::FocusInfo {
        control_type: automation::control_type_of(capture.control_type),
        writable: capture.is_editable,
        has_text_pattern: capture.has_selection || !capture.document_text.is_empty(),
        has_selection: capture.has_selection,
        bounds,
    });
    let is_keyboard = matches!(event, hooks::TriggerEvent::KeyboardSelection | hooks::TriggerEvent::CustomHotkey | hooks::TriggerEvent::LongPress);
    trace::log(format!(
        "classify inputs: is_keyboard={} selection_intent=true verified={} point_control={:?} point_writable={:?} point_has_selection={:?} point_has_text_pattern={:?} point_parent={:?}",
        is_keyboard,
        verification,
        point_info.map(|p| p.control_type),
        point_info.map(|p| p.writable),
        point_info.map(|p| p.has_selection),
        point_info.map(|p| p.has_text_pattern),
        point_info.and_then(|p| p.parent_control_type),
    ));
    let decision = triggers::classify(
        &class_of(hwnd),
        &class_of(root),
        "",
        raw_point,
        focused,
        point_info.map(|p| p.control_type),
        point_info.map(|p| p.writable).unwrap_or(false),
        point_info.map(|p| p.has_selection).unwrap_or(false),
        point_info.map(|p| p.has_text_pattern).unwrap_or(false),
        is_keyboard,
        true,
        verification,
        point_info.and_then(|p| p.parent_control_type),
    );
    trace::log(format!(
        "trigger verdict: event={event:?} decision={decision:?} hwnd_class={:?} root_class={:?}",
        class_of(hwnd),
        class_of(root),
    ));
    if decision.case == triggers::TriggerCase::Unsupported {
        trace::log("trigger bail: decision=Unsupported");
        return;
    }
    let effective = config::effective_actions(settings);
    let allow_llm = !settings.encrypted_api_key.is_empty();
    let actions = visible_actions(&effective, allow_llm, decision);
    trace::log(format!(
        "visible_actions: count={} names={:?}",
        actions.len(),
        actions.iter().map(|(_, a)| a.name.clone()).collect::<Vec<_>>(),
    ));
    if actions.is_empty() {
        trace::log("trigger bail: no visible actions");
        return;
    }
    *last_capture = Some(capture);
    *child = spawn_overlay(state_path, dismiss_path, &actions, raw_point, settings.overlay_icon_only, settings.theme);
    *visible = actions.into_iter().map(|(i, _)| i).collect();
    *spawned_at = Instant::now();
    trace::log(format!("overlay spawn requested: visible={visible:?} child_set={}", child.is_some()));
}

fn visible_actions(
    actions: &[config::ActionProfile],
    allow_llm: bool,
    decision: triggers::TriggerDecision,
) -> Vec<(usize, config::ActionProfile)> {
    let mut out = Vec::new();
    for (index, action) in actions.iter().enumerate() {
        let visible = actions::is_visible(action, decision.is_editable, decision.has_text, allow_llm);
        trace::log(format!(
            "action filter: idx={} name={:?} is_editable={} has_text={} allow_llm={} visible={}",
            index, action.name, decision.is_editable, decision.has_text, allow_llm, visible,
        ));
        if visible {
            out.push((index, action.clone()));
        }
    }
    out
}

fn spawn_overlay(
    state_path: &std::path::Path,
    dismiss_path: &std::path::Path,
    actions: &[(usize, config::ActionProfile)],
    point: (i32, i32),
    icon_only: bool,
    theme: config::Theme,
) -> Option<Child> {
    let dpi = monitor_dpi_for(point);
    let point = to_logical_with_dpi(point, dpi);
    let buttons: Vec<overlay::OverlayButton> = actions
        .iter()
        .map(|(_, a)| {
            let mode = if icon_only && !a.icon.is_empty() {
                config::ButtonDisplayMode::IconOnly
            } else {
                a.display_mode
            };
            match mode {
                config::ButtonDisplayMode::TextOnly => overlay::OverlayButton {
                    text: a.name.clone(),
                    icon: None,
                },
                config::ButtonDisplayMode::IconOnly => overlay::OverlayButton {
                    text: String::new(),
                    icon: if a.icon.is_empty() {
                        None
                    } else {
                        Some(a.icon.clone())
                    },
                },
                config::ButtonDisplayMode::TextAndIcon => overlay::OverlayButton {
                    text: a.name.clone(),
                    icon: if a.icon.is_empty() {
                        None
                    } else {
                        Some(a.icon.clone())
                    },
                },
            }
        })
        .collect();
    let content_w = buttons
        .iter()
        .map(|b| {
            let text = if b.text.is_empty() {
                0.0
            } else {
                b.text.chars().count() as f32 * 7.0 + 20.0
            };
            let icon = if b.icon.is_some() { 18.0 } else { 0.0 };
            (text + icon).max(44.0)
        })
        .sum::<f32>();
    let width = content_w + 10.0 * (buttons.len().saturating_sub(1) as f32) + 24.0;
    let area = to_logical_rect(popup::work_area(), dpi);
    let width_i = width as i32;
    let x = (point.0 - width_i / 2).clamp(
        area.left + 4,
        (area.right - width_i - 4).max(area.left + 4),
    );
    let y = if point.1 - 56 >= area.top + 4 {
        point.1 - 56
    } else {
        (point.1 + 12)
            .min(area.bottom - 52)
            .max(area.top + 4)
    };
    let state = overlay::OverlayState {
        buttons: buttons.clone(),
        x,
        y,
        width,
        theme,
    };
    trace::log(format!("spawn_overlay: point={point:?} width={width_i} x={x} y={y} buttons={}", buttons.len()));
    let _ = std::fs::remove_file(dismiss_path);
    let json = serde_json::to_string(&state).unwrap_or_default();
    if std::fs::write(state_path, json).is_err() {
        trace::log("spawn_overlay: failed to write state json");
        return None;
    }
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            trace::log(format!("spawn_overlay: current_exe failed: {e}"));
            return None;
        }
    };
    match Command::new(exe)
        .arg("--overlay")
        .arg("--state")
        .arg(state_path)
        .arg("--dismiss")
        .arg(dismiss_path)
        .spawn()
    {
        Ok(child) => {
            trace::log(format!("spawn_overlay: child spawned pid={:?} state={state_path:?} dismiss={dismiss_path:?}", child.id()));
            Some(child)
        }
        Err(e) => {
            trace::log(format!("spawn_overlay: spawn failed: {e}"));
            None
        }
    }
}

fn spawn_child(mode: &str, args: &[String]) -> Option<Child> {
    let exe = std::env::current_exe().ok()?;
    let mut command = Command::new(exe);
    command.arg(mode);
    for arg in args {
        command.arg(arg);
    }
    command.spawn().ok()
}

#[allow(clippy::too_many_arguments)]
fn execute(
    action: &config::ActionProfile,
    capture: Option<&automation::CaptureResult>,
    settings: &config::AppSettings,
    llm_tx: &std::sync::mpsc::Sender<LlmOutcome>,
    index: usize,
    point: (i32, i32),
    anchor: (i32, i32, i32, i32),
    processing_state_path: &std::path::Path,
    processing_dismiss_path: &std::path::Path,
    processing_child: &mut Option<Child>,
) -> bool {
    let effective_capture = match automation::capture() {
        Some(fresh) if !fresh.selected_text.trim().is_empty() => Some(fresh),
        _ => capture.cloned(),
    };
    let selected = effective_capture.as_ref().map(|c| c.selected_text.clone()).unwrap_or_default();
    let action_type = action.action_type();
    match action_type {
        actions::ActionType::DirectCopy => {
            clipboard::copy_to_clipboard(&selected);
        }
        actions::ActionType::Cut => {
            clipboard::copy_to_clipboard(&selected);
            clipboard::send_vk(0x2E);
        }
        actions::ActionType::Paste => {
            clipboard::paste();
        }
        actions::ActionType::SimulateKey => {
            if let Some(vk) = actions::simulate_key_vk(&action.prompt_format) {
                clipboard::send_vk(vk);
            }
        }
        actions::ActionType::SelectAll => {
            clipboard::select_all();
        }
        actions::ActionType::Browser => {
            clipboard::browser_search(&selected);
        }
        _ => {
            let (prompt, system) = actions::build_prompt(action, &selected);
            let api_key = dpapi::unprotect(&settings.encrypted_api_key).unwrap_or_default();
            let request = llm::LlmRequest {
                base_url: settings.api_base_url.clone(),
                api_key,
                model: settings.model_name.clone(),
                prompt,
                system,
            };
            let tx = llm_tx.clone();
            let captured = effective_capture;
            std::thread::spawn(move || {
                let text = llm::call(&request);
                let _ = tx.send(LlmOutcome {
                    action_index: index,
                    text,
                    capture: captured,
                    anchor,
                });
            });
            let pill_text = i18n::text(&settings.language, "Str_Processing");
            spawn_processing_pill(
                settings,
                &pill_text,
                anchor,
                processing_state_path,
                processing_dismiss_path,
                processing_child,
            );
            trace::log(format!("LLM request dispatched: {}", action.name));
            return true;
        }
    }
    trace::log(format!("executed {} point={:?}", action.name, point));
    false
}

fn dismiss_processing_pill(child: &mut Option<Child>, path: &std::path::Path) {
    if child.is_some() {
        let _ = std::fs::write(path, "1");
        trace::log("processing pill dismiss: flag written");
    }
}

fn retire_processing_pill(child: &mut Option<Child>, path: &std::path::Path) {
    if child.is_none() {
        return;
    }
    let _ = std::fs::write(path, "1");
    let start = Instant::now();
    while child.is_some() && start.elapsed() < std::time::Duration::from_millis(400) {
        if let Some(c) = child.as_mut() {
            if let Ok(Some(_)) = c.try_wait() {
                *child = None;
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    if let Some(mut c) = child.take() {
        let _ = c.kill();
        trace::log("processing pill: exit wait timed out, killed");
    }
}

fn spawn_processing_pill(
    settings: &config::AppSettings,
    text: &str,
    anchor: (i32, i32, i32, i32),
    state_path: &std::path::Path,
    dismiss_path: &std::path::Path,
    processing_child: &mut Option<Child>,
) {
    let cursor = cursor_point();
    let dpi = monitor_dpi_for(cursor);
    let logical = to_logical_rect(
        popup::RectData {
            left: anchor.0,
            top: anchor.1,
            right: anchor.2,
            bottom: anchor.3,
        },
        dpi,
    );
    let width = (text.chars().count() as f32 * 7.0 + 54.0).max(120.0).min(280.0);
    let state = processing::ProcessingState {
        x: logical.left,
        y: logical.top,
        width,
        height: 40.0,
        text: text.to_string(),
        theme: settings.theme,
    };
    if let Ok(json) = serde_json::to_string(&state) {
        if std::fs::write(state_path, json).is_ok() {
            let _ = std::fs::remove_file(dismiss_path);
            let child = spawn_child(
                "--processing",
                &[
                    String::from("--state"),
                    state_path.to_string_lossy().into_owned(),
                    String::from("--dismiss"),
                    dismiss_path.to_string_lossy().into_owned(),
                ],
            );
            match child {
                Some(c) => {
                    *processing_child = Some(c);
                    trace::log("processing pill spawned");
                }
                None => trace::log("processing pill spawn failed"),
            }
        } else {
            trace::log("processing pill state write failed");
        }
    } else {
        trace::log("processing pill state serialize failed");
    }
}

fn show_error_popup(
    outcome: LlmOutcome,
    settings: &config::AppSettings,
    popup_path: &std::path::Path,
    popup_child: &mut Option<Child>,
) {
    let error = match outcome.text {
        Ok(_) => return,
        Err(e) => e,
    };
    trace::log(format!("LLM failed: {error}"));
    if popup_child.is_some() {
        return;
    }
    let cursor_raw = cursor_point();
    let dpi = monitor_dpi_for(cursor_raw);
    let selection = outcome
        .capture
        .as_ref()
        .and_then(|c| c.selection_rect)
        .map(|r| {
            to_logical_rect(
                popup::RectData {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                },
                dpi,
            )
        });
    let action_bar = to_logical_rect(
        popup::RectData {
            left: outcome.anchor.0,
            top: outcome.anchor.1,
            right: outcome.anchor.2,
            bottom: outcome.anchor.3,
        },
        dpi,
    );
    let cursor = to_logical_with_dpi(cursor_raw, dpi);
    let size = (420, 180);
    let (x, y) = popup::calculate_position(
        settings.popup_placement,
        cursor,
        selection,
        Some(action_bar),
        to_logical_rect(popup::work_area(), dpi),
        size,
    );
    let state = popup::PopupState {
        text: error.clone(),
        mode: settings.popup_placement,
        cursor,
        selection,
        action_bar: Some(action_bar),
        x,
        y,
        width: size.0 as f32,
        height: size.1 as f32,
        auto_close_seconds: if settings.popup_auto_close_enabled {
            Some(settings.popup_auto_close_seconds)
        } else {
            None
        },
        theme: settings.theme,
        error: Some(error),
    };
    if let Ok(json) = serde_json::to_string(&state) {
        if std::fs::write(popup_path, json).is_ok() {
            let child = spawn_child(
                "--popup",
                &[String::from("--state"), popup_path.to_string_lossy().into_owned()],
            );
            match child {
                Some(c) => {
                    *popup_child = Some(c);
                    trace::log("LLM error popup opened");
                }
                None => trace::log("LLM error popup spawn failed"),
            }
        } else {
            trace::log("LLM error popup state write failed");
        }
    }
}

fn apply_llm_result(
    outcome: LlmOutcome,
    settings: &config::AppSettings,
    popup_path: &std::path::Path,
    popup_child: &mut Option<Child>,
) {
    let text = match outcome.text {
        Ok(text) => text,
        Err(error) => {
            trace::log(format!("LLM failed: {error}"));
            return;
        }
    };
    let effective = config::effective_actions(settings);
    let action = match effective.get(outcome.action_index) {
        Some(action) => action.clone(),
        None => return,
    };
    match action.action_type() {
        actions::ActionType::Replace => {
            automation::replace_selection(&text);
            trace::log("LLM Replace applied");
        }
        actions::ActionType::Copy => {
            clipboard::copy_to_clipboard(&text);
            trace::log("LLM result copied");
        }
        _ => {
            if popup_child.is_some() {
                return;
            }
            let cursor_raw = cursor_point();
            let dpi = monitor_dpi_for(cursor_raw);
            let selection = outcome
                .capture
                .as_ref()
                .and_then(|c| c.selection_rect)
                .map(|r| {
                    to_logical_rect(
                        popup::RectData {
                            left: r.left,
                            top: r.top,
                            right: r.right,
                            bottom: r.bottom,
                        },
                        dpi,
                    )
                });
            let action_bar = to_logical_rect(
                popup::RectData {
                    left: outcome.anchor.0,
                    top: outcome.anchor.1,
                    right: outcome.anchor.2,
                    bottom: outcome.anchor.3,
                },
                dpi,
            );
            let cursor = to_logical_with_dpi(cursor_raw, dpi);
            let size = (420, 180);
            let (x, y) = popup::calculate_position(
                settings.popup_placement,
                cursor,
                selection,
                Some(action_bar),
                to_logical_rect(popup::work_area(), dpi),
                size,
            );
            let state = popup::PopupState {
                text: text.clone(),
                mode: settings.popup_placement,
                cursor,
                selection,
                action_bar: Some(action_bar),
                x,
                y,
                width: size.0 as f32,
                height: size.1 as f32,
                auto_close_seconds: if settings.popup_auto_close_enabled {
                    Some(settings.popup_auto_close_seconds)
                } else {
                    None
                },
                theme: settings.theme,
                error: None,
            };
            if let Ok(json) = serde_json::to_string(&state) {
                if std::fs::write(popup_path, json).is_ok() {
                    let child = spawn_child(
                        "--popup",
                        &[String::from("--state"), popup_path.to_string_lossy().into_owned()],
                    );
                    match child {
                        Some(c) => {
                            *popup_child = Some(c);
                            trace::log("LLM popup opened");
                        }
                        None => trace::log("LLM popup spawn failed"),
                    }
                } else {
                    trace::log("LLM popup state write failed");
                }
            }
        }
    }
}

fn dismiss(path: &std::path::Path, last_dismiss: &mut Instant, overlay_running: bool) {
    if !overlay_running {
        trace::log("dismiss: skipped (no overlay running)");
        return;
    }
    let _ = std::fs::write(path, "1");
    trace::log("dismiss: flag written");
    *last_dismiss = Instant::now();
}

fn cursor_point() -> (i32, i32) {
    let mut point = POINT { x: 0, y: 0 };
    let _ = unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}

fn monitor_dpi_for(pt: (i32, i32)) -> u32 {
    let monitor = unsafe {
        windows::Win32::Graphics::Gdi::MonitorFromPoint(
            POINT { x: pt.0, y: pt.1 },
            windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
        )
    };
    if !monitor.0.is_null() {
        let mut xi = 0u32;
        let mut yi = 0u32;
        let ok = unsafe {
            windows::Win32::UI::HiDpi::GetDpiForMonitor(
                monitor,
                windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI,
                &mut xi,
                &mut yi,
            )
        };
        if ok.is_ok() && xi > 0 {
            return xi;
        }
    }
    unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() }
}

fn to_logical_with_dpi(pt: (i32, i32), dpi: u32) -> (i32, i32) {
    if dpi > 0 && dpi != 96 {
        (
            (pt.0 as i64 * 96 / dpi as i64) as i32,
            (pt.1 as i64 * 96 / dpi as i64) as i32,
        )
    } else {
        pt
    }
}

fn to_logical_rect(r: popup::RectData, dpi: u32) -> popup::RectData {
    let (l, t) = to_logical_with_dpi((r.left, r.top), dpi);
    let (rt, b) = to_logical_with_dpi((r.right, r.bottom), dpi);
    popup::RectData {
        left: l,
        top: t,
        right: rt,
        bottom: b,
    }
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
            windows::core::w!("ToastBar action bar"),
        )
    }
    .ok()?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
    Some(rect)
}
