use windows::core::IUnknown;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, SAFEARRAY,
};
use windows::Win32::System::Ole::SafeArrayDestroy;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
    IUIAutomationTextRange, IUIAutomationTextRangeArray, IUIAutomationValuePattern,
    UIA_TextPatternId, UIA_ValuePatternId,
};

pub struct CaptureResult {
    pub focused_element_name: String,
    pub focused_class: String,
    pub control_type: i32,
    pub selected_text: String,
    pub document_text: String,
    pub value_text: String,
    pub union_rect: Option<RECT>,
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
            Some(u) => RECT {
                left: u.left.min(r.left),
                top: u.top.min(r.top),
                right: u.right.max(r.right),
                bottom: u.bottom.max(r.bottom),
            },
            None => r,
        });
    }
    union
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

fn element_name(elem: &IUIAutomationElement) -> String {
    unsafe { elem.CurrentName() }
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn element_class(elem: &IUIAutomationElement) -> String {
    unsafe { elem.CurrentClassName() }
        .map(|s| s.to_string())
        .unwrap_or_default()
}



fn element_control_type(elem: &IUIAutomationElement) -> i32 {
    unsafe { elem.CurrentControlType() }
        .map(|v| v.0)
        .unwrap_or(0)
}

fn element_value(elem: &IUIAutomationElement) -> Option<String> {
    let pattern: IUIAutomationValuePattern =
        unsafe { elem.GetCurrentPatternAs(UIA_ValuePatternId) }.ok()?;
    let value = unsafe { pattern.CurrentValue() }.ok()?;
    Some(value.to_string())
}

fn read_text_selection(
    elem: &IUIAutomationElement,
) -> Option<(String, String, Option<RECT>)> {
    let pattern: IUIAutomationTextPattern =
        unsafe { elem.GetCurrentPatternAs(UIA_TextPatternId) }.ok()?;
    let document_text = unsafe { pattern.DocumentRange() }
        .ok()
        .and_then(|range| unsafe { range.GetText(-1) }.ok())
        .map(|s| s.to_string())
        .unwrap_or_default();
    let ranges: IUIAutomationTextRangeArray = unsafe { pattern.GetSelection() }.ok()?;
    let len = unsafe { ranges.Length() }.unwrap_or(0);
    let mut text = String::new();
    let mut union_rect: Option<RECT> = None;
    for i in 0..len {
        if let Ok(range) = unsafe { ranges.GetElement(i) } {
            if let Ok(bstr) = unsafe { range.GetText(-1) } {
                text.push_str(&bstr.to_string());
            }
            if let Some(rect) = range_bounding_rect(&range) {
                union_rect = Some(match union_rect {
                    Some(u) => RECT {
                        left: u.left.min(rect.left),
                        top: u.top.min(rect.top),
                        right: u.right.max(rect.right),
                        bottom: u.bottom.max(rect.bottom),
                    },
                    None => rect,
                });
            }
        }
    }
    Some((text, document_text, union_rect))
}

pub fn capture() -> Option<CaptureResult> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let automation: IUIAutomation = unsafe {
        CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER)
    }
    .ok()?;

    let elem: IUIAutomationElement = unsafe { automation.GetFocusedElement() }.ok()?;
    let (selected_text, document_text, union_rect) = read_text_selection(&elem)
        .unwrap_or_else(|| (String::new(), String::new(), None));
    let value_text = if selected_text.is_empty() {
        element_value(&elem).unwrap_or_default()
    } else {
        String::new()
    };

    Some(CaptureResult {
        focused_element_name: element_name(&elem),
        focused_class: element_class(&elem),
        control_type: element_control_type(&elem),
        selected_text,
        document_text,
        value_text,
        union_rect,
    })
}
