use toastbar::config::{self, AppSettings};

#[test]
fn installed_settings_file_deserializes() {
    let path = config::config_path();
    if !path.exists() {
        return;
    }
    let json = std::fs::read_to_string(&path).expect("read settings");
    if let Err(error) = serde_json::from_str::<AppSettings>(&json) {
        panic!("settings compatibility: {error}");
    }
}
