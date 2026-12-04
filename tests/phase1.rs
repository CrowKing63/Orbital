use toastbar::actions::{self, ActionType};
use toastbar::config::{self, ActionProfile, AppSettings, ButtonDisplayMode, QuickActionKind};
use toastbar::triggers::{self, ControlType, FocusInfo, TriggerCase};

fn action(name: &str, result: &str, requires: Option<bool>) -> ActionProfile {
    ActionProfile {
        name: name.into(),
        icon: String::new(),
        prompt_format: String::new(),
        result_action: result.into(),
        requires_selection: requires,
        display_mode: ButtonDisplayMode::TextAndIcon,
        clean_output: false,
    }
}

#[test]
fn selection_required_defaults_match_csharp() {
    assert!(action("Test", "Replace", None).is_selection_required());
    assert!(action("Test", "Browser", None).is_selection_required());
    assert!(!action("Test", "Paste", None).is_selection_required());
    assert!(!action("Test", "SimulateKey", None).is_selection_required());
    assert!(action("Test", "Paste", Some(true)).is_selection_required());
}

#[test]
fn visibility_matrix() {
    assert!(!actions::is_visible(&action("Cut", "Cut", None), false, true, false));
    assert!(actions::is_visible(&action("Copy", "DirectCopy", None), false, true, false));
    assert!(!actions::is_visible(&action("Copy", "DirectCopy", None), true, false, false));
    assert!(actions::is_visible(&action("Paste", "Paste", None), true, true, false));
    assert!(actions::is_visible(&action("Paste", "Paste", None), true, false, false));
    assert!(!actions::is_visible(&action("Translate", "Replace", None), true, true, false));
    assert!(actions::is_visible(&action("Translate", "Replace", None), true, true, true));
}

#[test]
fn action_type_parsing_and_keys() {
    assert_eq!(ActionType::parse("DirectCopy"), ActionType::DirectCopy);
    assert_eq!(ActionType::parse("bogus"), ActionType::Popup);
    assert!(ActionType::is_known("Popup"));
    assert!(!ActionType::is_known("bogus"));
    assert!(ActionType::Replace.requires_llm());
    assert!(!ActionType::Browser.requires_llm());
    assert_eq!(actions::simulate_key_vk("Enter"), Some(0x0D));
    assert_eq!(actions::simulate_key_vk("esc"), Some(0x1B));
    assert_eq!(actions::simulate_key_vk("unknown"), None);
}

#[test]
fn settings_normalization_and_defaults() {
    let mut settings = AppSettings::default();
    settings.popup_auto_close_seconds = 0;
    config::normalize(&mut settings);
    assert_eq!(settings.popup_auto_close_seconds, 20);
    assert_eq!(settings.actions.len(), 3);
    assert_eq!(settings.quick_actions.len(), 6);
    assert_eq!(settings.api_base_url, "https://openrouter.ai/api/v1");
    assert_eq!(settings.model_name, "nvidia/nemotron-3.5-lightning:free");
}

#[test]
fn action_pack_import_validation() {
    let mut settings = AppSettings::default();
    let valid = r#"[{"Name":"Custom","Icon":"","PromptFormat":"","ResultAction":"Browser","RequiresSelection":true,"DisplayMode":"TextAndIcon","CleanOutput":false}]"#;
    config::import_actions(valid, false, &mut settings).unwrap();
    assert_eq!(settings.actions.len(), 3);
    assert!(config::quick_entry(&mut settings, QuickActionKind::Browser).enabled);

    let duplicate = r#"[{"Name":"Translate","Icon":"","PromptFormat":"","ResultAction":"Replace","RequiresSelection":true,"DisplayMode":"TextAndIcon","CleanOutput":false},{"Name":"translate","Icon":"","PromptFormat":"","ResultAction":"Replace","RequiresSelection":true,"DisplayMode":"TextAndIcon","CleanOutput":false}]"#;
    assert!(config::import_actions(duplicate, false, &mut settings).is_err());

    let bad = r#"[{"Name":"","Icon":"","PromptFormat":"","ResultAction":"Browser","RequiresSelection":true,"DisplayMode":"TextAndIcon","CleanOutput":false}]"#;
    assert!(config::import_actions(bad, true, &mut settings).is_err());

    let exported = config::export_actions(&settings);
    config::import_actions(&exported, true, &mut settings).unwrap();
    assert_eq!(settings.actions.len(), 3);
    assert_eq!(settings.quick_actions.len(), 6);
}

#[test]
fn classifier_excludes_shell_and_uses_focus() {
    let focused = FocusInfo {
        control_type: ControlType::Document,
        writable: true,
        has_text_pattern: true,
        has_selection: true,
        bounds: Some((0, 0, 100, 100)),
    };
    let decision = triggers::classify(
        "RichEditD2DPT", "Notepad", "notepad", (10, 10), Some(focused), None,
        false, false, false, false, true, true, None,
    );
    assert_eq!(decision.case, TriggerCase::InputField);
    assert!(decision.is_editable);
    assert!(decision.has_text);

    let excluded = triggers::classify(
        "SysListView32", "Progman", "explorer", (10, 10), Some(focused), None,
        false, false, false, false, true, true, None,
    );
    assert_eq!(excluded.case, TriggerCase::Unsupported);
}

#[test]
fn classifier_point_and_browser_paths() {
    let decision = triggers::classify(
        "Chrome_WidgetWin_1", "Chrome_WidgetWin_1", "chrome", (10, 10), None,
        Some(ControlType::Group), false, false, false, false, true, true, Some(ControlType::Group),
    );
    assert_eq!(decision.case, TriggerCase::OutsideSelection);

    let decision = triggers::classify(
        "RichEditD2DPT", "Notepad", "notepad", (10, 10), None,
        Some(ControlType::Edit), true, true, false, false, true, true, None,
    );
    assert_eq!(decision.case, TriggerCase::InputField);

    let decision = triggers::classify(
        "SomeClass", "SomeRoot", "app", (10, 10), None,
        Some(ControlType::Document), false, false, false, false, true, false, None,
    );
    assert_eq!(decision.case, TriggerCase::Unsupported);
}

#[test]
fn prompt_building() {
    let mut a = action("Translate", "Replace", None);
    a.prompt_format = "Translate: {text}".into();
    a.clean_output = true;
    let (prompt, system) = actions::build_prompt(&a, "hello");
    assert_eq!(prompt, "Translate: hello");
    assert!(system.unwrap().starts_with("Return only the processed result"));
}

#[test]
fn url_encode_handles_korean_and_ascii() {
    assert_eq!(toastbar::clipboard::url_encode("hello world"), "hello+world");
    assert_eq!(toastbar::clipboard::url_encode("한글테스트"), "%ED%95%9C%EA%B8%80%ED%85%8C%EC%8A%A4%ED%8A%B8");
    assert_eq!(toastbar::clipboard::url_encode("a&b=c"), "a%26b%3Dc");
}
