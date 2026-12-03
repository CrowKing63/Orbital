#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionType {
    Replace,
    Copy,
    Popup,
    Browser,
    DirectCopy,
    Cut,
    Paste,
    SimulateKey,
    SelectAll,
}

impl ActionType {
    pub fn parse(value: &str) -> Self {
        match value.trim() {
            "Replace" => Self::Replace,
            "Copy" => Self::Copy,
            "Popup" => Self::Popup,
            "Browser" => Self::Browser,
            "DirectCopy" => Self::DirectCopy,
            "Cut" => Self::Cut,
            "Paste" => Self::Paste,
            "SimulateKey" => Self::SimulateKey,
            "SelectAll" => Self::SelectAll,
            _ => Self::Popup,
        }
    }

    pub fn is_known(value: &str) -> bool {
        !matches!(Self::parse(value), Self::Popup) || value.trim() == "Popup"
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Replace => "Replace",
            Self::Copy => "Copy",
            Self::Popup => "Popup",
            Self::Browser => "Browser",
            Self::DirectCopy => "DirectCopy",
            Self::Cut => "Cut",
            Self::Paste => "Paste",
            Self::SimulateKey => "SimulateKey",
            Self::SelectAll => "SelectAll",
        }
    }

    pub fn requires_llm(self) -> bool {
        matches!(self, Self::Replace | Self::Copy | Self::Popup)
    }

    pub fn requires_write(self) -> bool {
        matches!(self, Self::Paste | Self::Cut | Self::SimulateKey | Self::Replace)
    }
}

pub fn is_visible(
    action: &crate::config::ActionProfile,
    is_editable: bool,
    has_text: bool,
    allow_llm: bool,
) -> bool {
    let action_type = action.action_type();
    if action_type.requires_llm() && !allow_llm {
        return false;
    }
    if action.is_selection_required() && !has_text {
        return false;
    }
    if action_type.requires_write() && !is_editable {
        return false;
    }
    true
}

pub fn build_prompt(action: &crate::config::ActionProfile, selected_text: &str) -> (String, Option<String>) {
    let prompt = action.prompt_format.replace("{text}", selected_text);
    let system = if action.clean_output {
        Some(String::from(
            "Return only the processed result. Do not include any explanation, preamble, commentary, or extra text.",
        ))
    } else {
        None
    };
    (prompt, system)
}

pub fn simulate_key_vk(name: &str) -> Option<u16> {
    match name.trim().to_ascii_lowercase().as_str() {
        "enter" | "return" => Some(0x0D),
        "space" => Some(0x20),
        "delete" => Some(0x2E),
        "backspace" => Some(0x08),
        "escape" | "esc" => Some(0x1B),
        "tab" => Some(0x09),
        _ => None,
    }
}
