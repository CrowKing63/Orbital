use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PopupPlacementMode {
    BottomRight,
    NearCursor,
    NearSelection,
    NearActionBar,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ButtonDisplayMode {
    #[default]
    TextAndIcon,
    TextOnly,
    IconOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct ActionProfile {
    pub name: String,
    pub icon: String,
    pub prompt_format: String,
    pub result_action: String,
    pub requires_selection: Option<bool>,
    #[serde(default)]
    pub display_mode: ButtonDisplayMode,
    #[serde(default)]
    pub clean_output: bool,
}

impl Default for ActionProfile {
    fn default() -> Self {
        Self {
            name: String::new(),
            icon: String::new(),
            prompt_format: String::new(),
            result_action: String::from("Popup"),
            requires_selection: None,
            display_mode: ButtonDisplayMode::TextAndIcon,
            clean_output: false,
        }
    }
}

impl ActionProfile {
    pub fn action_type(&self) -> super::actions::ActionType {
        super::actions::ActionType::parse(&self.result_action)
    }

    pub fn is_selection_required(&self) -> bool {
        self.requires_selection.unwrap_or_else(|| {
            !matches!(
                self.action_type(),
                super::actions::ActionType::Paste | super::actions::ActionType::SimulateKey
            )
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct AppSettings {
    pub encrypted_api_key: String,
    pub api_base_url: String,
    pub model_name: String,
    pub run_at_startup: bool,
    pub theme: Theme,
    pub language: String,
    pub actions: Vec<ActionProfile>,
    pub hotkey_modifiers: u32,
    pub hotkey_virtual_key: u32,
    pub enable_drag_trigger: bool,
    pub enable_double_click_trigger: bool,
    pub enable_long_press_trigger: bool,
    pub enable_keyboard_selection_trigger: bool,
    pub sound_enabled: bool,
    pub popup_placement: PopupPlacementMode,
    pub popup_auto_close_enabled: bool,
    pub popup_auto_close_seconds: i32,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            encrypted_api_key: String::new(),
            api_base_url: "https://openrouter.ai/api/v1".into(),
            model_name: "nvidia/nemotron-3.5-lightning:free".into(),
            run_at_startup: false,
            theme: Theme::Dark,
            language: "en".into(),
            actions: vec![
                action("Copy", "\u{E8C8}", "DirectCopy", true),
                action("Cut", "\u{E8C6}", "Cut", true),
                action("Paste", "\u{E77F}", "Paste", false),
                action("Select All", "\u{E8B3}", "SelectAll", false),
                action(
                    "Translate",
                    "\u{E8C1}",
                    "Replace",
                    true,
                ),
                action(
                    "Summarize",
                    "\u{E7C3}",
                    "Popup",
                    true,
                ),
                action(
                    "Polish",
                    "\u{E70F}",
                    "Replace",
                    true,
                ),
                action("Search", "\u{E721}", "Browser", true),
            ],
            hotkey_modifiers: 0,
            hotkey_virtual_key: 0,
            enable_drag_trigger: true,
            enable_double_click_trigger: true,
            enable_long_press_trigger: true,
            enable_keyboard_selection_trigger: true,
            sound_enabled: true,
            popup_placement: PopupPlacementMode::BottomRight,
            popup_auto_close_enabled: true,
            popup_auto_close_seconds: 20,
        }
    }
}

fn action(name: &str, icon: &str, result_action: &str, requires_selection: bool) -> ActionProfile {
    let prompt_format = match name {
        "Translate" => "Translate the following to Korean organically: {text}".into(),
        "Summarize" => "Summarize the following in 3 lines: {text}".into(),
        "Polish" => "Correct grammar and make this sound professional: {text}".into(),
        _ => String::new(),
    };
    ActionProfile {
        name: name.into(),
        icon: icon.into(),
        prompt_format,
        result_action: result_action.into(),
        requires_selection: Some(requires_selection),
        display_mode: ButtonDisplayMode::TextAndIcon,
        clean_output: matches!(name, "Translate" | "Polish"),
    }
}

pub fn normalize(settings: &mut AppSettings) {
    if settings.popup_auto_close_seconds < 1 {
        settings.popup_auto_close_seconds = 20;
    }
}

pub fn config_path() -> PathBuf {
    if cfg!(feature = "portable") {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("settings.json")))
            .unwrap_or_else(|| PathBuf::from("settings.json"))
    } else {
        let appdata = std::env::var("APPDATA").unwrap_or_else(|_| String::from("."));
        PathBuf::from(appdata).join("Orbital").join("settings.json")
    }
}

fn migrate_legacy() {
    if cfg!(feature = "portable") {
        return;
    }
    let appdata = match std::env::var("APPDATA") {
        Ok(value) => std::path::PathBuf::from(value),
        Err(_) => return,
    };
    let old = appdata.join("Orbit");
    let new = appdata.join("Orbital");
    if new.exists() || !old.exists() {
        return;
    }
    let _ = std::fs::rename(old, new);
}

pub fn load() -> (AppSettings, bool) {
    migrate_legacy();
    let path = config_path();
    if !path.exists() {
        let settings = AppSettings::default();
        let _ = save(&settings);
        return (settings, false);
    }
    match std::fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|json| serde_json::from_str::<AppSettings>(&json).map_err(|e| e.to_string()))
    {
        Ok(mut settings) => {
            normalize(&mut settings);
            (settings, false)
        }
        Err(_) => {
            let backup = path.with_extension("json.corrupt.bak");
            let _ = std::fs::rename(&path, &backup);
            let settings = AppSettings::default();
            let _ = save(&settings);
            (settings, true)
        }
    }
}

pub fn save(settings: &AppSettings) -> Result<(), String> {
    let path = config_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

pub fn export_actions(settings: &AppSettings) -> String {
    serde_json::to_string_pretty(&settings.actions).unwrap_or_default()
}

pub fn apply_startup(enable: bool) -> Result<(), String> {
    use windows::core::w;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
        REG_VALUE_TYPE,
    };
    let path = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let mut key = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path,
            None,
            None,
            windows::Win32::System::Registry::REG_OPEN_CREATE_OPTIONS(0),
            KEY_WRITE,
            None,
            &mut key,
            None,
        )
    }
        .ok()
        .map_err(|e| e.to_string())?;
    let result = if enable {
        let exe = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .into_owned();
        let value = format!("\"{exe}\"");
        let bytes = value.encode_utf16().chain(std::iter::once(0)).collect::<Vec<_>>();
        let data = unsafe { std::slice::from_raw_parts(bytes.as_ptr() as *const u8, bytes.len() * 2) };
        unsafe { RegSetValueExW(key, w!("Orbital"), None, REG_VALUE_TYPE(1), Some(data)) }
    } else {
        let code = unsafe { RegDeleteValueW(key, w!("Orbital")) };
        if code == ERROR_FILE_NOT_FOUND {
            WIN32_ERROR(0)
        } else {
            code
        }
    };
    let _ = unsafe { windows::Win32::System::Registry::RegCloseKey(key) };
    result.ok().map_err(|e| e.to_string())
}

pub fn import_actions(json: &str, replace: bool, settings: &mut AppSettings) -> Result<(), String> {
    let mut imported: Vec<ActionProfile> =
        serde_json::from_str(json).map_err(|e| format!("Invalid JSON format: {e}"))?;
    if imported.is_empty() {
        return Err("No valid actions found in file.".into());
    }
    let mut names = std::collections::HashSet::new();
    for action in &mut imported {
        let name = action.name.trim().to_string();
        if name.is_empty() {
            return Err("Invalid action: Name is required.".into());
        }
        if action.result_action.trim().is_empty()
            || super::actions::ActionType::parse(&action.result_action)
                == super::actions::ActionType::Popup
                && !super::actions::ActionType::is_known(&action.result_action)
        {
            return Err(format!(
                "Invalid action '{name}': ResultAction is required or unknown."
            ));
        }
        let key = name.to_ascii_lowercase();
        action.name = name;
        if !names.insert(key) {
            return Err(format!(
                "Duplicate action name '{}' found in import file.",
                action.name
            ));
        }
    }
    if replace {
        settings.actions = imported;
    } else {
        for action in imported {
            let key = action.name.to_ascii_lowercase();
            if !settings
                .actions
                .iter()
                .any(|a| a.name.to_ascii_lowercase() == key)
            {
                settings.actions.push(action);
            }
        }
    }
    Ok(())
}
