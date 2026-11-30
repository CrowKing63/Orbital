use std::sync::mpsc::Sender;
use std::sync::OnceLock;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::trace;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetAncestor, GetClassNameW, GetClientRect, GetCursorPos, GetSystemMetrics,
    GetWindowRect, MSLLHOOKSTRUCT, KBDLLHOOKSTRUCT, WindowFromPoint,
};

const WH_MOUSE_LL: windows::Win32::UI::WindowsAndMessaging::WINDOWS_HOOK_ID = windows::Win32::UI::WindowsAndMessaging::WH_MOUSE_LL;
const WH_KEYBOARD_LL: windows::Win32::UI::WindowsAndMessaging::WINDOWS_HOOK_ID = windows::Win32::UI::WindowsAndMessaging::WH_KEYBOARD_LL;
const WM_LBUTTONDOWN: u32 = 513u32;
const WM_LBUTTONUP: u32 = 514u32;
const WM_RBUTTONDOWN: u32 = 516u32;
const WM_KEYDOWN: u32 = 256u32;
const WM_KEYUP: u32 = 257u32;
const WM_SYSKEYDOWN: u32 = 260u32;
const WM_SYSKEYUP: u32 = 261u32;
const VK_SHIFT: u32 = 0x10;
const VK_LSHIFT: u32 = 0xA0;
const VK_RSHIFT: u32 = 0xA1;
const VK_CONTROL: u32 = 0x11;
const VK_LCONTROL: u32 = 0xA2;
const VK_RCONTROL: u32 = 0xA3;
const VK_ESCAPE: u32 = 0x1B;
const VK_A: u32 = 0x41;
const VK_C: u32 = 0x43;
const VK_X: u32 = 0x58;
const VK_V: u32 = 0x56;
const CLIPBOARD_SHORTCUT_EXTRA_INFO: usize = 0x4F524254;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TriggerEvent {
    MouseUp,
    LongPress,
    DoubleClickIntermediate,
    DoubleClickRelease,
    TripleClickRelease,
    KeyboardSelection,
    Escape,
    ClipboardShortcut,
}

static EVENT_TX: OnceLock<Sender<TriggerEvent>> = OnceLock::new();

pub fn set_event_sender(tx: Sender<TriggerEvent>) {
    let _ = EVENT_TX.set(tx);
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
    pending_keyboard_selection: bool,
}

static MOUSE: OnceLock<Mutex<MouseState>> = OnceLock::new();
static KEYBOARD: OnceLock<Mutex<KeyboardState>> = OnceLock::new();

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
    KEYBOARD.get_or_init(|| Mutex::new(KeyboardState {
        shift_down: false,
        ctrl_down: false,
        pending_keyboard_selection: false,
    }))
}

static MOUSE_HOOK: OnceLock<std::sync::Mutex<Option<usize>>> = OnceLock::new();
static KEYBOARD_HOOK: OnceLock<std::sync::Mutex<Option<usize>>> = OnceLock::new();

fn get_mouse_hook() -> Option<windows::Win32::UI::WindowsAndMessaging::HHOOK> {
    let guard = MOUSE_HOOK.get().unwrap().lock().unwrap();
    guard.as_ref().copied().map(|addr| windows::Win32::UI::WindowsAndMessaging::HHOOK(addr as *mut core::ffi::c_void))
}

fn get_keyboard_hook() -> Option<windows::Win32::UI::WindowsAndMessaging::HHOOK> {
    let guard = KEYBOARD_HOOK.get().unwrap().lock().unwrap();
    guard.as_ref().copied().map(|addr| windows::Win32::UI::WindowsAndMessaging::HHOOK(addr as *mut core::ffi::c_void))
}

fn set_mouse_hook(h: windows::Win32::UI::WindowsAndMessaging::HHOOK) {
    let addr = h.0 as usize;
    MOUSE_HOOK.get_or_init(|| std::sync::Mutex::new(None)).lock().unwrap().replace(addr);
}

fn set_keyboard_hook(h: windows::Win32::UI::WindowsAndMessaging::HHOOK) {
    let addr = h.0 as usize;
    KEYBOARD_HOOK.get_or_init(|| std::sync::Mutex::new(None)).lock().unwrap().replace(addr);
}

fn class_of(hwnd: HWND) -> String {
    if hwnd.0.is_null() {
        return String::from("<null>");
    }
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n as usize])
}

fn is_system_shell_hwnd(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    if n == 0 {
        return false;
    }
    let s = String::from_utf16_lossy(&buf[..n as usize]);
    matches!(s.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW")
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
    };
    let mouse_hook = mouse_hook.map_err(|e| format!("mouse hook: {e}"))?;
    set_mouse_hook(mouse_hook);

    let keyboard_hook = unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(keyboard_hook_callback),
            None,
            0,
        )
    };
    let keyboard_hook = keyboard_hook.map_err(|e| format!("keyboard hook: {e}"))?;
    set_keyboard_hook(keyboard_hook);

    Ok(())
}

pub fn uninstall() {
    if let Some(h) = get_mouse_hook() {
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(h) };
    }
    if let Some(h) = get_keyboard_hook() {
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(h) };
    }
}

fn next_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let hhk = get_mouse_hook();
    unsafe { CallNextHookEx(hhk, code, wparam, lparam) }
}

fn next_keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let hhk = get_keyboard_hook();
    unsafe { CallNextHookEx(hhk, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_hook_callback(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let msg = wparam.0 as u32;
    if code < 0 {
        return next_mouse(code, wparam, lparam);
    }

    if msg == WM_LBUTTONDOWN {
        let hs = unsafe { *(lparam.0 as *const MSLLHOOKSTRUCT) };
        let pt = (hs.pt.x, hs.pt.y);
        let hwnd = unsafe { WindowFromPoint(hs.pt) };
        let root = unsafe { GetAncestor(hwnd, windows::Win32::UI::WindowsAndMessaging::GA_ROOT) };
        let root = if root.0.is_null() { hwnd } else { root };
        let inside_client = is_point_in_client(root, pt) && !is_system_shell_hwnd(root);

        let now = Instant::now();
        let mut m = mouse().lock().unwrap();

        let ms_since_last = m.last_click_time.elapsed().as_millis();
        let ddx = (pt.0 - m.last_click_pos.0).abs();
        let ddy = (pt.1 - m.last_click_pos.1).abs();
        let double_time = unsafe { GetDoubleClickTime() } as u128;
        let cx = unsafe { GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXDOUBLECLK) };
        let cy = unsafe { GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CYDOUBLECLK) };
        let within = inside_client && ms_since_last <= double_time && ddx <= cx && ddy <= cy;

        if within && m.chain_count < 3 {
            m.chain_count += 1;
        } else {
            m.chain_count = 1;
        }

        let continuation = within && m.chain_count > 1;
        m.is_double_click = continuation && m.chain_count == 2;
        m.is_triple_click = continuation && m.chain_count == 3;
        m.triple_click_down = m.is_triple_click;
        m.last_click_time = now;
        m.last_click_pos = pt;
        m.button_down_pos = Some(pt);
        m.button_down_time = Some(now);
        m.dragged = false;
        let fire_double_intermediate = m.is_double_click;
        m.long_pressed = false;

        trace::log(format!(
            "mouse down pt=({},{}) root={} inside={} chain={} dbl={} triple={}",
            pt.0, pt.1, class_of(root), inside_client, m.chain_count,
            m.is_double_click, m.is_triple_click
        ));

        drop(m);
        spawn_long_press_check();

        if fire_double_intermediate {
            send_trigger(TriggerEvent::DoubleClickIntermediate);
        }
    } else if msg == WM_LBUTTONUP {
        let hs = unsafe { *(lparam.0 as *const MSLLHOOKSTRUCT) };
        let pt = (hs.pt.x, hs.pt.y);
        let mut m = mouse().lock().unwrap();

        let is_triple = m.is_triple_click;
        let is_double = m.is_double_click;
        let long_pressed = m.long_pressed;
        let dragged = m.dragged;
        let button_down_pos = m.button_down_pos;

        let root = {
            let hwnd = unsafe { WindowFromPoint(hs.pt) };
            let r = unsafe { GetAncestor(hwnd, windows::Win32::UI::WindowsAndMessaging::GA_ROOT) };
            if r.0.is_null() { hwnd } else { r }
        };
        let inside = is_point_in_client(root, pt) && !is_system_shell_hwnd(root);

        trace::log(format!(
            "mouse up pt=({},{}) root={} inside={} triple={} double={} long={} dragged={}",
            pt.0, pt.1, class_of(root), inside, is_triple, is_double, long_pressed, dragged
        ));

        if let Some(down) = button_down_pos {
            let dx = (pt.0 - down.0).abs();
            let dy = (pt.1 - down.1).abs();
            let within_threshold = dx <= 8 && dy <= 8;

            if is_triple {
                if inside { send_trigger(TriggerEvent::TripleClickRelease); }
            } else if is_double {
                if inside { send_trigger(TriggerEvent::DoubleClickRelease); }
            } else if long_pressed && within_threshold {
                if inside { send_trigger(TriggerEvent::LongPress); }
            } else if !long_pressed && (dx > 8 || dy > 8) && dragged {
                if inside { send_trigger(TriggerEvent::MouseUp); }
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
        let mut m = mouse().lock().unwrap();
        m.triple_click_down = false;
    }

    next_mouse(code, wparam, lparam)
}

fn spawn_long_press_check() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(300));
        let mut m = mouse().lock().unwrap();
        if m.button_down_pos.is_some() && m.dragged == false {
            let mut cursor = POINT { x: 0, y: 0 };
            if unsafe { GetCursorPos(&mut cursor) }.is_ok() {
                if let Some(down) = m.button_down_pos {
                    let dx = (cursor.x - down.0).abs();
                    let dy = (cursor.y - down.1).abs();
                    if dx <= 8 && dy <= 8 {
                        m.long_pressed = true;
                    }
                }
            }
        }
    });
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

    let marker = ks.dwExtraInfo == CLIPBOARD_SHORTCUT_EXTRA_INFO;
    if marker {
        return next_keyboard(code, wparam, lparam);
    }

    let is_key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let is_key_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

    if is_key_down {
        let mut k = keyboard().lock().unwrap();
        if vk == VK_SHIFT || vk == VK_LSHIFT || vk == VK_RSHIFT {
            k.shift_down = true;
        }
        if vk == VK_CONTROL || vk == VK_LCONTROL || vk == VK_RCONTROL {
            k.ctrl_down = true;
        }

        const NAV_KEYS: [u32; 8] = [0x25, 0x26, 0x27, 0x28, 0x21, 0x22, 0x23, 0x24];
        if k.shift_down && NAV_KEYS.contains(&vk) {
            k.pending_keyboard_selection = true;
        }
        if k.ctrl_down && vk == VK_A {
            k.pending_keyboard_selection = true;
        }
        if k.ctrl_down && (vk == VK_C || vk == VK_X || vk == VK_V) {
            send_trigger(TriggerEvent::ClipboardShortcut);
        }
    } else if is_key_up {
        let mut k = keyboard().lock().unwrap();
        if vk == VK_ESCAPE {
            send_trigger(TriggerEvent::Escape);
        }
        if (vk == VK_SHIFT || vk == VK_LSHIFT || vk == VK_RSHIFT) && k.pending_keyboard_selection {
            k.pending_keyboard_selection = false;
            send_trigger(TriggerEvent::KeyboardSelection);
        }
        if vk == VK_A && k.pending_keyboard_selection {
            k.pending_keyboard_selection = false;
            send_trigger(TriggerEvent::KeyboardSelection);
        }
        if vk == VK_SHIFT || vk == VK_LSHIFT || vk == VK_RSHIFT {
            k.shift_down = false;
        }
        if vk == VK_CONTROL || vk == VK_LCONTROL || vk == VK_RCONTROL {
            k.ctrl_down = false;
        }
    }

    next_keyboard(code, wparam, lparam)
}
