use windows::core::IUnknown;
use windows::Win32::Foundation::{RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, SAFEARRAY};
use windows::Win32::UI::Accessibility::CUIAutomation;
use windows::Win32::System::Ole::SafeArrayDestroy;
use windows::Win32::UI::Accessibility::{IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern, IUIAutomationTextRange, IUIAutomationTextRangeArray, UIA_TextPatternId};

pub struct CaptureResult {
    pub focused_element_name: String,
    pub selected_text: String,
    pub union_rect: Option<RECT>,
}

fn range_bounding_rect(range: &IUIAutomationTextRange) -> Option<RECT> {
    let ptr = unsafe { range.GetBoundingRectangles() }.ok()?;
    if ptr.is_null() {
        return None;
    }
    let rect = unsafe { parse_rect_array(ptr) };
    let _ = unsafe { SafeArrayDestroy(ptr) };
    rect
}

unsafe fn parse_rect_array(sa_ptr: *const SAFEARRAY) -> Option<RECT> {
    let sa = unsafe { &*sa_ptr };
    if sa.cDims != 1 {
        return None;
    }
    let count = sa.rgsabound[0].cElements as usize;
    if sa.cbElements as usize != std::mem::size_of::<RECT>() {
        return None;
    }
    if sa.pvData.is_null() || count == 0 {
        return None;
    }
    let data = sa.pvData as *const RECT;
    let mut union: Option<RECT> = None;
    for i in 0..count {
        let r = unsafe { *data.offset(i as isize) };
        union = Some(match union {
            Some(u) => RECT { left: u.left.min(r.left), top: u.top.min(r.top), right: u.right.max(r.right), bottom: u.bottom.max(r.bottom) },
            None => r,
        });
    }
    union
}

fn focused_element_ok(elem: &IUIAutomationElement) -> String {
    let v = unsafe { elem.GetCurrentPropertyValue(windows::Win32::UI::Accessibility::UIA_NamePropertyId) };
    match v {
        Ok(_) => "ok".to_string(),
        Err(_) => "ok".to_string(),
    }
}

pub fn capture() -> Option<CaptureResult> {
    let automation: IUIAutomation = unsafe {
        CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER)
            .expect("CoCreateInstance IUIAutomation 실패")
    };

    let elem: IUIAutomationElement = unsafe { automation.GetFocusedElement() }.ok()?;

    let pattern: IUIAutomationTextPattern = unsafe { elem.GetCurrentPatternAs(UIA_TextPatternId) }.ok()?;

    let ranges: IUIAutomationTextRangeArray = unsafe { pattern.GetSelection() }.ok()?;

    let len = unsafe { ranges.Length() }.unwrap_or(0);
    let mut text = String::new();
    let mut union_rect: Option<RECT> = None;
    for i in 0..len {
        if let Ok(r) = unsafe { ranges.GetElement(i) } {
            if let Ok(bstr) = unsafe { r.GetText(i32::MAX) } {
                text.push_str(&bstr.to_string());
            }
            if let Some(r) = range_bounding_rect(&r) {
                union_rect = Some(match union_rect {
                    Some(u) => RECT { left: u.left.min(r.left), top: u.top.min(r.top), right: u.right.max(r.right), bottom: u.bottom.max(r.bottom) },
                    None => r,
                });
            }
        }
    }

    Some(CaptureResult {
        focused_element_name: focused_element_ok(&elem),
        selected_text: text,
        union_rect,
    })
}
