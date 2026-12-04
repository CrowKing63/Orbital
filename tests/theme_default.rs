use toastbar::config::{AppSettings, Theme};

#[test]
fn missing_theme_key_defaults_to_system() {
    let s: AppSettings = serde_json::from_str("{}").unwrap();
    assert_eq!(s.theme, Theme::System);
}
