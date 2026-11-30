use windows::core::IUnknown;
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, SAFEARRAY};
use windows::Win32::System::Ole::SafeArrayDestroy;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
    IUIAutomationTextRange, IUIAutomationTextRangeArray, IUIAutomationValuePattern,
    UIA_TextPatternId, UIA_ValuePatternId,
};

use crate::triggers::ControlType;

pub fn control_type_of(value: i32) -> ControlType {
    match value {
        50004 => ControlType::Edit,
        50005 => ControlType::ComboBox,
        50030 => ControlType::Document,
        50033 => ControlType::Pane,
        50020 => ControlType::Text,
        50015 => ControlType::Group,
        _ => ControlType::Other,
    }
}

#[derive(Debug, Clone)]
pub struct CaptureResult {
    pub element_name: String,
    pub class_name: String,
    pub control_type: i32,
    pub selected_text: String,
    pub document_text: String,
    pub value_text: String,
    pub selection_rect: Option<RECT>,
    pub is_editable: bool,
    pub has_selection: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct PointElement {
    pub control_type: ControlType,
    pub writable: bool,
    pub has_text_pattern: bool,
    pub has_selection: bool,
    pub parent_control_type: Option<ControlType>,
}

fn ensure_com() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

fn automation() -> Option<IUIAutomation> {
    ensure_com();
    unsafe { CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER) }.ok()
}

fn control_type(value: i32) -> ControlType {
    match value {
        50004 => ControlType::Edit,
        50005 => ControlType::ComboBox,
        50030 => ControlType::Document,
        50033 => ControlType::Pane,
        50020 => ControlType::Text,
        50015 => ControlType::Group,
        _ => ControlType::Other,
    }
}

fn element_control_type(elem: &IUIAutomationElement) -> i32 {
    unsafe { elem.CurrentControlType() }
        .map(|v| v.0)
        .unwrap_or(0)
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

fn element_writable(elem: &IUIAutomationElement) -> bool {
    if let Ok(pattern) = unsafe { elem.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) } {
        if let Ok(read_only) = unsafe { pattern.CurrentIsReadOnly() } {
            return !read_only.as_bool();
        }
    }
    let ty = control_type(element_control_type(elem));
    let focusable = unsafe { elem.CurrentIsKeyboardFocusable() }
        .map(|v| v.as_bool())
        .unwrap_or(false);
    match ty {
        ControlType::Edit | ControlType::ComboBox => true,
        ControlType::Document => focusable,
        ControlType::Pane => unsafe { elem.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) }.is_ok() && focusable,
        _ => false,
    }
}

unsafe fn parse_rect_array(sa_ptr: *const SAFEARRAY) -> Option<RECT> {
    let sa = unsafe { &*sa_ptr };
    if sa.cDims != 1 || sa.cbElements as usize != std::mem::size_of::<RECT>() {
        return None;
    }
    let count = sa.rgsabound[0].cElements as usize;
    if count == 0 || sa.pvData.is_null() {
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

fn selection_rect(range: &IUIAutomationTextRange) -> Option<RECT> {
    let ptr = unsafe { range.GetBoundingRectangles() }.ok()?;
    if ptr.is_null() {
        return None;
    }
    let rect = unsafe { parse_rect_array(ptr) };
    let _ = unsafe { SafeArrayDestroy(ptr) };
    rect
}

fn text_pattern(elem: &IUIAutomationElement) -> Option<IUIAutomationTextPattern> {
    unsafe { elem.GetCurrentPatternAs(UIA_TextPatternId) }.ok()
}

fn read_selection(elem: &IUIAutomationElement) -> (String, Option<RECT>) {
    let pattern = match text_pattern(elem) {
        Some(p) => p,
        None => return (String::new(), None),
    };
    let ranges: IUIAutomationTextRangeArray = match unsafe { pattern.GetSelection() } {
        Ok(r) => r,
        Err(_) => return (String::new(), None),
    };
    let len = unsafe { ranges.Length() }.unwrap_or(0);
    let mut text = String::new();
    let mut rect: Option<RECT> = None;
    for i in 0..len {
        if let Ok(range) = unsafe { ranges.GetElement(i) } {
            if let Ok(bstr) = unsafe { range.GetText(-1) } {
                text.push_str(&bstr.to_string());
            }
            if let Some(r) = selection_rect(&range) {
                rect = Some(match rect {
                    Some(u) => RECT {
                        left: u.left.min(r.left),
                        top: u.top.min(r.top),
                        right: u.right.max(r.right),
                        bottom: u.bottom.max(r.bottom),
                    },
                    None => r,
                });
            }
        }
    }
    (text, rect)
}

fn document_text(elem: &IUIAutomationElement) -> String {
    let pattern = match text_pattern(elem) {
        Some(p) => p,
        None => return String::new(),
    };
    unsafe { pattern.DocumentRange() }
        .ok()
        .and_then(|range| unsafe { range.GetText(-1) }.ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn value_text(elem: &IUIAutomationElement) -> String {
    unsafe { elem.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) }
        .ok()
        .and_then(|pattern| unsafe { pattern.CurrentValue() }.ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

pub fn capture() -> Option<CaptureResult> {
    let auto = automation()?;
    let elem: IUIAutomationElement = unsafe { auto.GetFocusedElement() }.ok()?;
    let (selected_text, selection_rect) = read_selection(&elem);
    let has_selection = !selected_text.trim().is_empty();
    Some(CaptureResult {
        element_name: element_name(&elem),
        class_name: element_class(&elem),
        control_type: element_control_type(&elem),
        selected_text: selected_text.clone(),
        document_text: document_text(&elem),
        value_text: if has_selection { String::new() } else { value_text(&elem) },
        selection_rect,
        is_editable: element_writable(&elem),
        has_selection,
    })
}

pub fn point_element(point: (i32, i32)) -> Option<PointElement> {
    let auto = automation()?;
    let elem = unsafe { auto.ElementFromPoint(POINT { x: point.0, y: point.1 }) }.ok()?;
    let ty = element_control_type(&elem);
    let (selected, _) = read_selection(&elem);
    let parent_type = unsafe { auto.ControlViewWalker() }
        .ok()
        .and_then(|walker| unsafe { walker.GetParentElement(&elem) }.ok())
        .map(|parent| control_type(element_control_type(&parent)));
    Some(PointElement {
        control_type: control_type(ty),
        writable: element_writable(&elem),
        has_text_pattern: text_pattern(&elem).is_some(),
        has_selection: !selected.trim().is_empty(),
        parent_control_type: parent_type,
    })
}

pub fn selection_bounds() -> Option<RECT> {
    let auto = automation()?;
    let elem: IUIAutomationElement = unsafe { auto.GetFocusedElement() }.ok()?;
    read_selection(&elem).1
}

pub fn replace_selection(text: &str) -> bool {
    let auto = match automation() {
        Some(a) => a,
        None => return false,
    };
    let elem: IUIAutomationElement = match unsafe { auto.GetFocusedElement() } {
        Ok(e) => e,
        Err(_) => return false,
    };
    let pattern = match text_pattern(&elem) {
        Some(p) => p,
        None => return false,
    };
    let ranges: IUIAutomationTextRangeArray = match unsafe { pattern.GetSelection() } {
        Ok(r) => r,
        Err(_) => return false,
    };
    let _range = match unsafe { ranges.GetElement(0) } {
        Ok(r) => r,
        Err(_) => return false,
    };
    crate::clipboard::copy_to_clipboard(text) && crate::clipboard::send_ctrl_key(0x56)
}

pub fn element_name_at(point: (i32, i32)) -> Option<String> {
    let auto = automation()?;
    let elem = unsafe { auto.ElementFromPoint(POINT { x: point.0, y: point.1 }) }.ok()?;
    Some(element_name(&elem))
}
