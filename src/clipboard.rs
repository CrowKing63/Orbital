use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
};

use crate::hooks::TOASTBAR_EXTRA_INFO;

fn key_event(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                time: 0,
                dwExtraInfo: TOASTBAR_EXTRA_INFO,
            },
        },
    }
}

pub fn send_vk(vk: u16) -> bool {
    let events = [key_event(vk, false), key_event(vk, true)];
    unsafe { SendInput(&events, std::mem::size_of::<INPUT>() as i32) == events.len() as u32 }
}

pub fn send_ctrl_key(vk: u16) -> bool {
    let events = [
        key_event(0x11, false),
        key_event(vk, false),
        key_event(vk, true),
        key_event(0x11, true),
    ];
    unsafe { SendInput(&events, std::mem::size_of::<INPUT>() as i32) == events.len() as u32 }
}

pub fn send_shift_key(vk: u16) -> bool {
    let events = [
        key_event(0x10, false),
        key_event(vk, false),
        key_event(vk, true),
        key_event(0x10, true),
    ];
    unsafe { SendInput(&events, std::mem::size_of::<INPUT>() as i32) == events.len() as u32 }
}

pub fn get_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT.0 as u32).ok();
        let result = handle.and_then(|h| {
            let global = windows::Win32::Foundation::HGLOBAL(h.0);
            let ptr = GlobalLock(global) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 {
                len += 1;
                if len > 1_000_000 {
                    break;
                }
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
            let _ = GlobalUnlock(global);
            Some(text)
        });
        let _ = CloseClipboard();
        result
    }
}

pub fn copy_to_clipboard(text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let hglobal = match GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
            Ok(h) => h,
            Err(_) => {
                let _ = CloseClipboard();
                return false;
            }
        };
        let ptr = GlobalLock(hglobal) as *mut u16;
        if ptr.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(units.as_ptr(), ptr, units.len());
        let _ = GlobalUnlock(hglobal);
        let ok = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(hglobal.0))).is_ok();
        let _ = CloseClipboard();
        ok
    }
}

pub fn paste() -> bool {
    std::thread::sleep(std::time::Duration::from_millis(150));
    send_ctrl_key(0x56)
}

pub fn select_all() -> bool {
    let ok = send_ctrl_key(0x41);
    std::thread::sleep(std::time::Duration::from_millis(100));
    ok
}

pub fn replace_selected_text(text: &str) -> bool {
    let backup = get_clipboard_text();
    let ok = copy_to_clipboard(text) && send_ctrl_key(0x56);
    if let Some(previous) = backup {
        let _ = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(120));
            copy_to_clipboard(&previous);
        })
        .join();
    }
    ok
}

pub fn url_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        if byte.is_ascii_alphanumeric() || *byte == b'-' || *byte == b'_' || *byte == b'.' || *byte == b'~' {
            out.push(*byte as char);
        } else if *byte == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn browser_search(text: &str) {
    let url = format!("https://www.google.com/search?q={}", url_encode(text));
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", &url])
        .spawn();
}
