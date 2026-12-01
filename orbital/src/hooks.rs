use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::trace;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetAncestor, GetClassNameW, GetClientRect, GetCursorPos, GetSystemMetrics,
    GetWindowRect, WindowFromPoint, GA_ROOT, MSLLHOOKSTRUCT, KBDLLHOOKSTRUCT, WH_KEYBOARD_LL,
    WH_MOUSE_LL,
};

pub const ORBITAL_EXTRA_INFO: usize = 0x4F524254;

const WM_LBUTTONDOWN: u32 = 513;
const WM_LBUTTONUP: u32 = 514;
const WM_RBUTTONDOWN: u32 = 516;
const WM_KEYDOWN: u32 = 256;
const WM_KEYUP: u32 = 257;
const WM_SYSKEYDOWN: u32 = 260;
const WM_SYSKEYUP: u32 = 261;
const VK_SHIFT: u32 = 0x10;
const VK_LSHIFT: u32 = 0xA0;
const VK_RSHIFT: u32 = 0xA1;
const VK_CONTROL: u32 = 0x11;
const VK_LCONTROL: u32 = 0xA2;
const VK_RCONTROL: u32 = 0xA3;
const VK_MENU: u32 = 0x12;
const VK_LMENU: u32 = 0xA4;
const VK_RMENU: u32 = 0xA5;
const VK_ESCAPE: u32 = 0x1B;
const VK_A: u32 = 0x41;
const VK_C: u32 = 0x43;
const VK_X: u32 = 0x58;
const VK_V: u32 = 0x56;
const NAV_KEYS: [u32; 8] = [0x25, 0x26, 0x27, 0x28, 0x21, 0x22, 0x23, 0x24];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TriggerEvent {
    MouseDown,
    RightClickDown,
    MouseUp,
    LongPress,
    DoubleClickIntermediate,
    DoubleClickRelease,
    TripleClickRelease,
    KeyboardSelection,
    Escape,
    ClipboardShortcut,
    CustomHotkey,
}

static EVENT_TX: OnceLock<Sender<TriggerEvent>> = OnceLock::new();
static HOTKEY_MODIFIERS: AtomicU32 = AtomicU32::new(0);
static HOTKEY_VIRTUAL_KEY: AtomicU32 = AtomicU32::new(0);

pub fn set_event_sender(tx: Sender<TriggerEvent>) {
    let _ = EVENT_TX.set(tx);
}

pub fn configure_hotkey(modifiers: u32, virtual_key: u32) {
    HOTKEY_MODIFIERS.store(modifiers, Ordering::Relaxed);
    HOTKEY_VIRTUAL_KEY.store(virtual_key, Ordering::Relaxed);
}

fn send_trigger(ev: TriggerEvent) {
    if let Some(tx) = EVENT_TX.get() {
        let _ = tx.send(ev);
    }
}

struct MouseState {
    chain_count: u32,
    is_double_click: bool,
    is_triple_click: bool,
    last_click_time: Instant,
    last_click_pos: (i32, i32),
    button_down_pos: Option<(i32, i32)>,
    button_down_time: Option<Instant>,
    dragged: bool,
    long_pressed: bool,
    triple_click_down: bool,
}

struct KeyboardState {
    shift_down: bool,
    ctrl_down: bool,
    alt_down: bool,
    pending_keyboard_selection: bool,
    hotkey_held: bool,
}

static MOUSE: OnceLock<Mutex<MouseState>> = OnceLock::new();
static KEYBOARD: OnceLock<Mutex<KeyboardState>> = OnceLock::new();
static LAST_DOWN_CLASS: OnceLock<Mutex<String>> = OnceLock::new();
static MOUSE_HOOK: OnceLock<Mutex<Option<usize>>> = OnceLock::new();
static KEYBOARD_HOOK: OnceLock<Mutex<Option<usize>>> = OnceLock::new();

fn mouse() -> &'static Mutex<MouseState> {
    MOUSE.get_or_init(|| {
        Mutex::new(MouseState {
            chain_count: 0,
            is_double_click: false,
            is_triple_click: false,
            last_click_time: Instant::now(),
            last_click_pos: (0, 0),
            button_down_pos: None,
            button_down_time: None,
            dragged: false,
            long_pressed: false,
            triple_click_down: false,
        })
    })
}

fn keyboard() -> &'static Mutex<KeyboardState> {
    KEYBOARD.get_or_init(|| {
        Mutex::new(KeyboardState {
            shift_down: false,
            ctrl_down: false,
            alt_down: false,
            pending_keyboard_selection: false,
            hotkey_held: false,
        })
    })
}

pub fn last_button_down_class() -> String {
    LAST_DOWN_CLASS
        .get_or_init(|| Mutex::new(String::new()))
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
}

fn class_of(hwnd: HWND) -> String {
    if hwnd.0.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n as usize])
}

fn root_of(hwnd: HWND) -> HWND {
    if hwnd.0.is_null() {
        return hwnd;
    }
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    if root.0.is_null() { hwnd } else { root }
}

fn is_system_shell_hwnd(hwnd: HWND) -> bool {
    let class = class_of(hwnd);
    matches!(
        class.as_str(),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW"
    )
}

fn system_dpi() -> u32 {
    unsafe { GetDpiForSystem() }
}

fn logical_pt(pt: (i32, i32)) -> (i32, i32) {
    let dpi = system_dpi();
    if dpi > 0 && dpi != 96 {
        let x = pt.0 as i64 * 96 / dpi as i64;
        let y = pt.1 as i64 * 96 / dpi as i64;
        (x as i32, y as i32)
    } else {
        pt
    }
}

fn is_point_in_client(hwnd: HWND, pt: (i32, i32)) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let mut rect = RECT::default();
    if unsafe { GetClientRect(hwnd, &mut rect) }.is_ok() {
        let mut origin = POINT { x: 0, y: 0 };
        if unsafe { ClientToScreen(hwnd, &mut origin) }.as_bool() {
            return pt.0 >= origin.x
                && pt.0 < origin.x + rect.right
                && pt.1 >= origin.y
                && pt.1 < origin.y + rect.bottom;
        }
    }
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
        return pt.0 >= rect.left && pt.0 < rect.right && pt.1 >= rect.top && pt.1 < rect.bottom;
    }
    false
}

pub fn install() -> Result<(), String> {
    let mouse_hook = unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowsHookExW(
            WH_MOUSE_LL,
            Some(mouse_hook_callback),
            None,
            0,
        )
    }
    .map_err(|e| format!("mouse hook: {e}"))?;
    MOUSE_HOOK
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap()
        .replace(mouse_hook.0 as usize);

    let keyboard_hook = unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(keyboard_hook_callback),
            None,
            0,
        )
    }
    .map_err(|e| format!("keyboard hook: {e}"))?;
    KEYBOARD_HOOK
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap()
        .replace(keyboard_hook.0 as usize);

    Ok(())
}

pub fn uninstall() {
    for slot in [&MOUSE_HOOK, &KEYBOARD_HOOK] {
        if let Some(guard) = slot.get() {
            if let Some(addr) = guard.lock().unwrap().take() {
                let handle = HWND(addr as *mut core::ffi::c_void);
                let hhook = windows::Win32::UI::WindowsAndMessaging::HHOOK(handle.0);
                let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(hhook) };
            }
        }
    }
}

unsafe extern "system" fn mouse_hook_callback(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code < 0 {
        return next_mouse(code, wparam, lparam);
    }
    let msg = wparam.0 as u32;

    if msg == WM_LBUTTONDOWN {
        let hs = unsafe { *(lparam.0 as *const MSLLHOOKSTRUCT) };
        let raw_pt = (hs.pt.x, hs.pt.y);
        let pt = logical_pt(raw_pt);
        let hwnd = unsafe { WindowFromPoint(windows::Win32::Foundation::POINT { x: pt.0, y: pt.1 }) };
        let root = root_of(hwnd);
        let inside = is_point_in_client(root, pt) && !is_system_shell_hwnd(root);
        let mut m = mouse().lock().unwrap();
        let elapsed = m.last_click_time.elapsed().as_millis();
        let dx = (pt.0 - m.last_click_pos.0).abs();
        let dy = (pt.1 - m.last_click_pos.1).abs();
        let double_time = unsafe { GetDoubleClickTime() } as u128;
        let cx = unsafe { GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXDOUBLECLK) };
        let cy = unsafe { GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CYDOUBLECLK) };
        let within = inside && elapsed <= double_time && dx <= cx && dy <= cy;
        trace::log(format!("dbl chain: raw={raw_pt:?} converted={pt:?} hwnd=0x{:X} root=0x{:X} inside={} within={} elapsed={}ms dx={} dy={} cx={} cy={} chain={}", hwnd.0 as usize, root.0 as usize, inside, within, elapsed, dx, dy, cx, cy, m.chain_count));
        m.chain_count = if within && m.chain_count < 3 {
            m.chain_count + 1
        } else {
            1
        };
        let continuation = within && m.chain_count > 1;
        m.is_double_click = continuation && m.chain_count == 2;
        m.is_triple_click = continuation && m.chain_count == 3;
        m.triple_click_down = m.is_triple_click;
        m.last_click_time = Instant::now();
        m.last_click_pos = pt;
        m.button_down_pos = Some(pt);
        m.button_down_time = Some(Instant::now());
        m.dragged = false;
        m.long_pressed = false;
        let fire_double_intermediate = m.is_double_click;
        if let Some(slot) = LAST_DOWN_CLASS.get() {
            *slot.lock().unwrap() = class_of(root);
        }
        drop(m);
        spawn_long_press_check();
        send_trigger(TriggerEvent::MouseDown);
        if fire_double_intermediate {
            send_trigger(TriggerEvent::DoubleClickIntermediate);
        }
    } else if msg == WM_LBUTTONUP {
        let hs = unsafe { *(lparam.0 as *const MSLLHOOKSTRUCT) };
        if hs.dwExtraInfo == ORBITAL_EXTRA_INFO {
            return next_mouse(code, wparam, lparam);
        }
        let raw_pt = (hs.pt.x, hs.pt.y);
        let pt = logical_pt(raw_pt);
        let mut m = mouse().lock().unwrap();
        let is_triple = m.is_triple_click;
        let is_double = m.is_double_click;
        let long_pressed = m.long_pressed;
        let dragged = m.dragged;
        let down = m.button_down_pos;
        let root = root_of(unsafe { WindowFromPoint(windows::Win32::Foundation::POINT { x: pt.0, y: pt.1 }) });
        let inside = is_point_in_client(root, pt) && !is_system_shell_hwnd(root);
        if let Some(start) = down {
            let dx = (pt.0 - start.0).abs();
            let dy = (pt.1 - start.1).abs();
            let near = dx <= 8 && dy <= 8;
            if is_triple && inside {
                send_trigger(TriggerEvent::TripleClickRelease);
            } else if is_double && inside {
                send_trigger(TriggerEvent::DoubleClickRelease);
            } else if long_pressed && near && inside {
                send_trigger(TriggerEvent::LongPress);
            } else if !long_pressed && (!near || dragged) && inside {
                send_trigger(TriggerEvent::MouseUp);
            }
        }
        m.is_double_click = false;
        m.is_triple_click = false;
        m.triple_click_down = false;
        m.long_pressed = false;
        m.dragged = false;
        m.button_down_pos = None;
        m.button_down_time = None;
    } else if msg == WM_RBUTTONDOWN {
        mouse().lock().unwrap().triple_click_down = false;
        send_trigger(TriggerEvent::RightClickDown);
    }

    next_mouse(code, wparam, lparam)
}

fn next_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let hhook = MOUSE_HOOK
        .get()
        .and_then(|slot| slot.lock().unwrap().as_ref().copied())
        .map(|addr| windows::Win32::UI::WindowsAndMessaging::HHOOK(addr as *mut core::ffi::c_void));
    unsafe { CallNextHookEx(hhook, code, wparam, lparam) }
}

unsafe extern "system" fn keyboard_hook_callback(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code < 0 {
        return next_keyboard(code, wparam, lparam);
    }
    let msg = wparam.0 as u32;
    let ks = unsafe { *(lparam.0 as *const KBDLLHOOKSTRUCT) };
    let vk = ks.vkCode;
    if ks.dwExtraInfo == ORBITAL_EXTRA_INFO {
        return next_keyboard(code, wparam, lparam);
    }
    let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    let mut k = keyboard().lock().unwrap();

    let mods = HOTKEY_MODIFIERS.load(Ordering::Relaxed);
    let target_vk = HOTKEY_VIRTUAL_KEY.load(Ordering::Relaxed);
    let ctrl_active = (mods & 0x02) != 0 && k.ctrl_down;
    let alt_active = (mods & 0x01) != 0 && k.alt_down;
    let shift_active = (mods & 0x04) != 0 && k.shift_down;
    let hotkey_mods_ok = mods == 0
        || (mods & 0x02 != 0) == ctrl_active
            && (mods & 0x01 != 0) == alt_active
            && (mods & 0x04 != 0) == shift_active;

    if is_down {
        if matches!(vk, VK_SHIFT | VK_LSHIFT | VK_RSHIFT) {
            k.shift_down = true;
        }
        if matches!(vk, VK_CONTROL | VK_LCONTROL | VK_RCONTROL) {
            k.ctrl_down = true;
        }
        if matches!(vk, VK_MENU | VK_LMENU | VK_RMENU) {
            k.alt_down = true;
        }
        if k.shift_down && NAV_KEYS.contains(&vk) {
            k.pending_keyboard_selection = true;
        }
        if k.ctrl_down && vk == VK_A {
            k.pending_keyboard_selection = true;
        }
        if k.ctrl_down && matches!(vk, VK_C | VK_X | VK_V) {
            send_trigger(TriggerEvent::ClipboardShortcut);
        }
        if target_vk != 0 && vk == target_vk && hotkey_mods_ok && !k.hotkey_held {
            k.hotkey_held = true;
            send_trigger(TriggerEvent::CustomHotkey);
        }
    } else if is_up {
        if vk == VK_ESCAPE {
            send_trigger(TriggerEvent::Escape);
        }
        if matches!(vk, VK_SHIFT | VK_LSHIFT | VK_RSHIFT) && k.pending_keyboard_selection {
            k.pending_keyboard_selection = false;
            send_trigger(TriggerEvent::KeyboardSelection);
        }
        if vk == VK_A && k.pending_keyboard_selection {
            k.pending_keyboard_selection = false;
            send_trigger(TriggerEvent::KeyboardSelection);
        }
        if matches!(vk, VK_SHIFT | VK_LSHIFT | VK_RSHIFT) {
            k.shift_down = false;
        }
        if matches!(vk, VK_CONTROL | VK_LCONTROL | VK_RCONTROL) {
            k.ctrl_down = false;
        }
        if matches!(vk, VK_MENU | VK_LMENU | VK_RMENU) {
            k.alt_down = false;
        }
        if target_vk != 0 && vk == target_vk {
            k.hotkey_held = false;
        }
    }
    drop(k);
    next_keyboard(code, wparam, lparam)
}

fn next_keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let hhook = KEYBOARD_HOOK
        .get()
        .and_then(|slot| slot.lock().unwrap().as_ref().copied())
        .map(|addr| windows::Win32::UI::WindowsAndMessaging::HHOOK(addr as *mut core::ffi::c_void));
    unsafe { CallNextHookEx(hhook, code, wparam, lparam) }
}

fn spawn_long_press_check() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(300));
        let mut m = mouse().lock().unwrap();
        if m.button_down_pos.is_none() || m.dragged {
            return;
        }
        let mut cursor = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut cursor) }.is_err() {
            return;
        }
        if let Some(down) = m.button_down_pos {
            if (cursor.x - down.0).abs() <= 8 && (cursor.y - down.1).abs() <= 8 {
                m.long_pressed = true;
            }
        }
    });
}
