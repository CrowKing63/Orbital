#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerCase {
    Unsupported,
    InputField,
    OutsideSelection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerDecision {
    pub case: TriggerCase,
    pub is_editable: bool,
    pub has_text: bool,
}

impl TriggerDecision {
    pub const UNSUPPORTED: Self = Self {
        case: TriggerCase::Unsupported,
        is_editable: false,
        has_text: false,
    };

    pub fn input_field(has_text: bool) -> Self {
        Self {
            case: TriggerCase::InputField,
            is_editable: true,
            has_text,
        }
    }

    pub fn outside_selection(has_text: bool) -> Self {
        Self {
            case: TriggerCase::OutsideSelection,
            is_editable: false,
            has_text,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlType {
    Edit,
    ComboBox,
    Document,
    Pane,
    Text,
    Group,
    Other,
}

#[derive(Debug, Clone, Copy)]
pub struct FocusInfo {
    pub control_type: ControlType,
    pub writable: bool,
    pub has_text_pattern: bool,
    pub has_selection: bool,
    pub bounds: Option<(i32, i32, i32, i32)>,
}

const EXCLUDED_ROOT_CLASSES: [&str; 4] = [
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Progman",
    "WorkerW",
];

const EXCLUDED_CONTROL_CLASSES: [&str; 4] = [
    "SHELLDLL_DefView",
    "SysListView32",
    "DirectUIHWND",
    "NamespaceTreeControl",
];

const BROWSER_CLASSES: [&str; 4] = [
    "Chrome_WidgetWin_1",
    "Chrome_WidgetWin_2",
    "Chrome_RenderWidgetHostHWND",
    "MozillaWindowClass",
];

const CLIPBOARD_EDITOR_CLASSES: [&str; 3] = ["Notepad++", "EmEditorMainFrame3", "EmEditorMainFrame4"];
const CLIPBOARD_EDITOR_PROCESSES: [&str; 3] = ["notepad++", "emeditor", "sublime_text"];

fn eq_ignore_case(value: &str, candidates: &[&str]) -> bool {
    candidates
        .iter()
        .any(|c| value.eq_ignore_ascii_case(c))
}

pub fn is_excluded(hwnd_class: &str, root_class: &str) -> bool {
    eq_ignore_case(root_class, &EXCLUDED_ROOT_CLASSES)
        || eq_ignore_case(hwnd_class, &EXCLUDED_CONTROL_CLASSES)
}

pub fn is_browser(hwnd_class: &str) -> bool {
    eq_ignore_case(hwnd_class, &BROWSER_CLASSES)
}

pub fn is_clipboard_fallback_editor(hwnd_class: &str, root_class: &str, process_name: &str) -> bool {
    eq_ignore_case(hwnd_class, &CLIPBOARD_EDITOR_CLASSES)
        || eq_ignore_case(root_class, &CLIPBOARD_EDITOR_CLASSES)
        || eq_ignore_case(process_name, &CLIPBOARD_EDITOR_PROCESSES)
}

#[allow(clippy::too_many_arguments)]
pub fn classify(
    hwnd_class: &str,
    root_class: &str,
    process_name: &str,
    point: (i32, i32),
    focused: Option<FocusInfo>,
    point_control: Option<ControlType>,
    point_writable: bool,
    point_has_selection: bool,
    is_keyboard: bool,
    selection_intent: bool,
    outside_selection_verified: bool,
    point_parent_control: Option<ControlType>,
) -> TriggerDecision {
    if is_excluded(hwnd_class, root_class) {
        return TriggerDecision::UNSUPPORTED;
    }

    if let Some(info) = focused {
        let allowed = matches!(
            info.control_type,
            ControlType::Edit
                | ControlType::Document
                | ControlType::ComboBox
                | ControlType::Text
                | ControlType::Pane
        ) || (info.control_type == ControlType::Other && info.writable && info.has_text_pattern);
        if allowed {
            let inside = if is_keyboard {
                true
            } else {
                match info.bounds {
                    Some((l, t, r, b)) => {
                        point.0 >= l && point.0 <= r && point.1 >= t && point.1 <= b
                    }
                    None => false,
                }
            };
            let trusted_editable = matches!(
                info.control_type,
                ControlType::Edit | ControlType::Document | ControlType::ComboBox
            ) && info.writable;
            let trusted_document = matches!(info.control_type, ControlType::Document)
                && info.has_text_pattern
                && inside;
            if inside || trusted_editable || trusted_document {
                if info.writable || trusted_document {
                    return TriggerDecision::input_field(info.has_selection);
                }
                if outside_selection_verified || !selection_intent {
                    return TriggerDecision::outside_selection(
                        selection_intent && outside_selection_verified,
                    );
                }
                return TriggerDecision::UNSUPPORTED;
            }
        }
    }

    if let Some(control_type) = point_control {
        match control_type {
            ControlType::Edit | ControlType::ComboBox => {
                return TriggerDecision::input_field(point_has_selection);
            }
            ControlType::Document => {
                return if point_writable {
                    TriggerDecision::input_field(point_has_selection)
                } else {
                    outside_or_unsupported(selection_intent, outside_selection_verified)
                };
            }
            ControlType::Pane if point_has_selection || has_text_pattern(point_control) => {
                return TriggerDecision::input_field(point_has_selection);
            }
            _ => {}
        }
        if let Some(parent) = point_parent_control {
            match parent {
                ControlType::Edit => return TriggerDecision::input_field(point_has_selection),
                ControlType::Document => {
                    return if point_writable {
                        TriggerDecision::input_field(point_has_selection)
                    } else {
                        outside_or_unsupported(selection_intent, outside_selection_verified)
                    };
                }
                ControlType::Group if control_type == ControlType::Text => {
                    return outside_or_unsupported(selection_intent, outside_selection_verified);
                }
                _ => {}
            }
        }
    }

    if is_browser(hwnd_class) {
        return outside_or_unsupported(selection_intent, outside_selection_verified);
    }
    if is_clipboard_fallback_editor(hwnd_class, root_class, process_name) {
        return TriggerDecision::input_field(true);
    }
    TriggerDecision::UNSUPPORTED
}

fn has_text_pattern(control: Option<ControlType>) -> bool {
    matches!(control, Some(ControlType::Pane))
}

fn outside_or_unsupported(selection_intent: bool, verified: bool) -> TriggerDecision {
    if !selection_intent {
        return TriggerDecision::outside_selection(false);
    }
    if verified {
        TriggerDecision::outside_selection(true)
    } else {
        TriggerDecision::UNSUPPORTED
    }
}
