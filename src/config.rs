use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    Dark,
    Light,
    System,
}

impl Default for Theme {
    fn default() -> Self {
        Self::System
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum QuickActionKind {
    DirectCopy,
    Cut,
    Paste,
    SelectAll,
    Browser,
    SimulateKey,
}

impl QuickActionKind {
    pub fn action_type(self) -> super::actions::ActionType {
        match self {
            Self::DirectCopy => super::actions::ActionType::DirectCopy,
            Self::Cut => super::actions::ActionType::Cut,
            Self::Paste => super::actions::ActionType::Paste,
            Self::SelectAll => super::actions::ActionType::SelectAll,
            Self::Browser => super::actions::ActionType::Browser,
            Self::SimulateKey => super::actions::ActionType::SimulateKey,
        }
    }
}

pub const QUICK_KINDS: [QuickActionKind; 6] = [
    QuickActionKind::DirectCopy,
    QuickActionKind::Cut,
    QuickActionKind::Paste,
    QuickActionKind::SelectAll,
    QuickActionKind::Browser,
    QuickActionKind::SimulateKey,
];

fn default_quick_key_name() -> String {
    "Enter".into()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct QuickActionConfig {
    pub kind: QuickActionKind,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_quick_key_name")]
    pub key_name: String,
}

impl Default for QuickActionConfig {
    fn default() -> Self {
        Self {
            kind: QuickActionKind::DirectCopy,
            enabled: false,
            key_name: default_quick_key_name(),
        }
    }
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

pub const API_PRESETS: [(&str, &str); 10] = [
    ("OpenRouter", "https://openrouter.ai/api/v1"),
    ("OpenAI", "https://api.openai.com/v1"),
    ("Groq", "https://api.groq.com/openai/v1"),
    ("Google Gemini", "https://generativelanguage.googleapis.com/v1beta/openai/"),
    ("DeepSeek", "https://api.deepseek.com/v1"),
    ("Mistral", "https://api.mistral.ai/v1"),
    ("Ollama (local)", "http://localhost:11434/v1"),
    ("LM Studio (local)", "http://localhost:1234/v1"),
    ("llama.cpp (local)", "http://localhost:8080/v1"),
    ("vLLM (local)", "http://localhost:8000/v1"),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct AppSettings {
    pub encrypted_api_key: String,
    pub api_base_url: String,
    pub model_name: String,
    pub run_at_startup: bool,
    pub theme: Theme,
    pub language: String,
    #[serde(default)]
    pub quick_actions: Vec<QuickActionConfig>,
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
    #[serde(default)]
    pub overlay_icon_only: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            encrypted_api_key: String::new(),
            api_base_url: "https://openrouter.ai/api/v1".into(),
            model_name: "nvidia/nemotron-3.5-lightning:free".into(),
            run_at_startup: false,
            theme: Theme::System,
            language: "en".into(),
            quick_actions: vec![
                QuickActionConfig {
                    kind: QuickActionKind::DirectCopy,
                    enabled: true,
                    key_name: String::new(),
                },
                QuickActionConfig {
                    kind: QuickActionKind::Cut,
                    enabled: true,
                    key_name: String::new(),
                },
                QuickActionConfig {
                    kind: QuickActionKind::Paste,
                    enabled: true,
                    key_name: String::new(),
                },
                QuickActionConfig {
                    kind: QuickActionKind::SelectAll,
                    enabled: true,
                    key_name: String::new(),
                },
                QuickActionConfig {
                    kind: QuickActionKind::Browser,
                    enabled: true,
                    key_name: String::new(),
                },
                QuickActionConfig {
                    kind: QuickActionKind::SimulateKey,
                    enabled: false,
                    key_name: "Enter".into(),
                },
            ],
            actions: vec![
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
            overlay_icon_only: false,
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
    for action in settings.actions.iter_mut() {
        action.requires_selection = Some(true);
        action.clean_output = true;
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
        PathBuf::from(appdata).join("ToastBar").join("settings.json")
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
    let new = appdata.join("ToastBar");
    if new.exists() || !old.exists() {
        return;
    }
    let _ = std::fs::rename(old, new);
}

pub fn quick_entry(settings: &mut AppSettings, kind: QuickActionKind) -> &mut QuickActionConfig {
    if !settings.quick_actions.iter().any(|q| q.kind == kind) {
        settings.quick_actions.push(QuickActionConfig {
            kind,
            enabled: false,
            key_name: default_quick_key_name(),
        });
    }
    settings
        .quick_actions
        .iter_mut()
        .find(|q| q.kind == kind)
        .unwrap()
}

fn quick_profile(kind: QuickActionKind, settings: &AppSettings) -> ActionProfile {
    let locale = settings.language.clone();
    let (name_key, icon): (&str, &str) = match kind {
        QuickActionKind::DirectCopy => ("Str_QuickCopy", "\u{E8C8}"),
        QuickActionKind::Cut => ("Str_QuickCut", "\u{E8C6}"),
        QuickActionKind::Paste => ("Str_QuickPaste", "\u{E77F}"),
        QuickActionKind::SelectAll => ("Str_QuickSelectAll", "\u{E8B3}"),
        QuickActionKind::Browser => ("Str_QuickSearch", "\u{E721}"),
        QuickActionKind::SimulateKey => ("Str_ActionSimulateKey", "\u{E765}"),
    };
    let prompt_format = if kind == QuickActionKind::SimulateKey {
        settings
            .quick_actions
            .iter()
            .find(|q| q.kind == kind)
            .map(|q| q.key_name.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Enter".into())
    } else {
        String::new()
    };
    ActionProfile {
        name: super::i18n::text(&locale, name_key),
        icon: icon.into(),
        prompt_format,
        result_action: kind.action_type().as_str().to_string(),
        requires_selection: Some(!matches!(
            kind,
            QuickActionKind::Paste | QuickActionKind::SelectAll | QuickActionKind::SimulateKey
        )),
        display_mode: ButtonDisplayMode::TextAndIcon,
        clean_output: false,
    }
}

pub fn effective_actions(settings: &AppSettings) -> Vec<ActionProfile> {
    let mut out = Vec::new();
    for kind in QUICK_KINDS {
        if settings.quick_actions.iter().any(|q| q.kind == kind && q.enabled) {
            out.push(quick_profile(kind, settings));
        }
    }
    out.extend(settings.actions.iter().cloned());
    out
}

pub fn migrate_quick_actions(settings: &mut AppSettings) -> bool {
    if !settings.quick_actions.is_empty() {
        return false;
    }
    let mut migrated = Vec::new();
    for kind in QUICK_KINDS {
        let action_type = kind.action_type();
        let found = settings.actions.iter().find(|a| a.action_type() == action_type);
        migrated.push(QuickActionConfig {
            kind,
            enabled: found.is_some(),
            key_name: found
                .map(|a| a.prompt_format.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Enter".into()),
        });
    }
    settings.quick_actions = migrated;
    settings.actions.retain(|a| a.action_type().requires_llm());
    true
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
            if migrate_quick_actions(&mut settings) {
                let _ = save(&mut settings);
            }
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
    let pack = serde_json::json!({
        "version": 2,
        "quick_actions": settings.quick_actions,
        "actions": settings.actions,
    });
    serde_json::to_string_pretty(&pack).unwrap_or_default()
}

pub fn is_packaged() -> bool {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().to_lowercase().contains("windowsapps"))
        .unwrap_or(false)
}

pub fn apply_startup(enable: bool) -> Result<(), String> {
    if is_packaged() {
        return Ok(());
    }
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
        unsafe { RegSetValueExW(key, w!("ToastBar"), None, REG_VALUE_TYPE(1), Some(data)) }
    } else {
        let code = unsafe { RegDeleteValueW(key, w!("ToastBar")) };
        if code == ERROR_FILE_NOT_FOUND {
            WIN32_ERROR(0)
        } else {
            code
        }
    };
    let _ = unsafe { windows::Win32::System::Registry::RegCloseKey(key) };
    result.ok().map_err(|e| e.to_string())
}

pub fn open_startup_apps_settings() -> Result<(), String> {
    use windows::core::w;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("ms-settings:startupapps"),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as isize;
    if code > 32 {
        Ok(())
    } else {
        Err(format!("시작 앱 설정을 열 수 없습니다 (code {code})"))
    }
}

pub fn import_actions(json: &str, replace: bool, settings: &mut AppSettings) -> Result<(), String> {
    use std::collections::HashSet;
    let trimmed = json.trim();
    #[derive(Deserialize)]
    struct PackFile {
        quick_actions: Option<Vec<QuickActionConfig>>,
        actions: Vec<ActionProfile>,
    }
    let (pack_quick, raw): (Option<Vec<QuickActionConfig>>, Vec<ActionProfile>) = if trimmed.starts_with('{') {
        let pack: PackFile = serde_json::from_str(trimmed).map_err(|e| format!("Invalid JSON format: {e}"))?;
        (pack.quick_actions, pack.actions)
    } else {
        let profiles: Vec<ActionProfile> =
            serde_json::from_str(trimmed).map_err(|e| format!("Invalid JSON format: {e}"))?;
        (None, profiles)
    };
    let mut ai_imported = Vec::new();
    let mut quick_kinds = HashSet::new();
    let mut simulate_key_name = String::new();
    let mut names = HashSet::new();
    for action in raw {
        let name = action.name.trim().to_string();
        if name.is_empty() {
            return Err("Invalid action: Name is required.".into());
        }
        if action.result_action.trim().is_empty() || !super::actions::ActionType::is_known(&action.result_action) {
            return Err(format!("Invalid action '{name}': ResultAction is required or unknown."));
        }
        let key = name.to_ascii_lowercase();
        if !names.insert(key) {
            return Err(format!("Duplicate action name '{}' found in import file.", name));
        }
        let action_type = super::actions::ActionType::parse(&action.result_action);
        if action_type.requires_llm() {
            ai_imported.push(action);
        } else {
            quick_kinds.insert(action_type);
            if action_type == super::actions::ActionType::SimulateKey && !action.prompt_format.trim().is_empty() {
                simulate_key_name = action.prompt_format.trim().to_string();
            }
        }
    }
    if let Some(entries) = pack_quick {
        for entry in entries {
            if entry.enabled {
                quick_kinds.insert(entry.kind.action_type());
                if entry.kind == QuickActionKind::SimulateKey && !entry.key_name.trim().is_empty() {
                    simulate_key_name = entry.key_name.trim().to_string();
                }
            }
        }
    }
    if ai_imported.is_empty() && quick_kinds.is_empty() {
        return Err("No valid actions found in file.".into());
    }
    if replace {
        settings.actions = ai_imported;
        for kind in QUICK_KINDS {
            let entry = quick_entry(settings, kind);
            entry.enabled = quick_kinds.contains(&kind.action_type());
            if kind == QuickActionKind::SimulateKey && !simulate_key_name.is_empty() {
                entry.key_name = simulate_key_name.clone();
            }
        }
    } else {
        for action in ai_imported {
            let key = action.name.to_ascii_lowercase();
            if !settings.actions.iter().any(|a| a.name.to_ascii_lowercase() == key) {
                settings.actions.push(action);
            }
        }
        for kind in QUICK_KINDS {
            if quick_kinds.contains(&kind.action_type()) {
                let entry = quick_entry(settings, kind);
                entry.enabled = true;
                if kind == QuickActionKind::SimulateKey && !simulate_key_name.is_empty() {
                    entry.key_name = simulate_key_name.clone();
                }
            }
        }
    }
    Ok(())
}
