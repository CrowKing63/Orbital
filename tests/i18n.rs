use toastbar::i18n::{has_key, supported_locales, text};
use serde_json::Map;

const ASSETS: &[(&str, &str)] = &[
    ("en", include_str!("../assets/strings/en.json")),
    ("ko", include_str!("../assets/strings/ko.json")),
    ("ja", include_str!("../assets/strings/ja.json")),
    ("zh", include_str!("../assets/strings/zh.json")),
    ("es", include_str!("../assets/strings/es.json")),
    ("fr", include_str!("../assets/strings/fr.json")),
    ("de", include_str!("../assets/strings/de.json")),
    ("pt", include_str!("../assets/strings/pt.json")),
    ("ru", include_str!("../assets/strings/ru.json")),
    ("it", include_str!("../assets/strings/it.json")),
];

fn parsed(index: usize) -> Map<String, serde_json::Value> {
    serde_json::from_str(ASSETS[index].1).unwrap_or_else(|error| panic!("invalid JSON: {error}"))
}

#[test]
fn all_locales_parse_as_json_objects() {
    let locales = supported_locales();
    assert_eq!(locales.len(), ASSETS.len());
    for (locale, json) in ASSETS {
        assert!(locales.contains(locale), "missing locale in supported_locales: {locale}");
        let strings: Map<String, serde_json::Value> =
            serde_json::from_str(json).unwrap_or_else(|error| panic!("{locale}: {error}"));
        assert!(!strings.is_empty(), "{locale} has no keys");
        assert!(strings.values().all(|value| value.is_string()), "{locale} has a non-string value");
    }
}

#[test]
fn english_has_more_than_100_keys() {
    assert!(parsed(0).len() > 100);
    assert_eq!(text("en", "Str_AppTitle"), "ToastBar");
}

#[test]
fn korean_values_remain_utf8() {
    let value = parsed(1).get("Str_Cancel").and_then(|value| value.as_str()).unwrap().to_string();
    assert_eq!(value, "\u{CDE8}\u{C18C}");
    assert!(value.chars().any(|ch| !ch.is_ascii()));
    assert!(!value.contains('\u{FFFD}'));
    assert_eq!(text("ko", "Str_Cancel"), value);
}

#[test]
fn japanese_values_remain_utf8() {
    let value = parsed(2).get("Str_Cancel").and_then(|value| value.as_str()).unwrap().to_string();
    assert_eq!(value, "\u{30AD}\u{30E3}\u{30F3}\u{30BB}\u{30EB}");
    assert_eq!(text("ja", "Str_Cancel"), value);
}

#[test]
fn fallback_for_unknown_locale_and_key() {
    assert_eq!(text("zz", "Str_AppTitle"), "ToastBar");
    assert_eq!(text("zh", "Str_General"), "General");
    assert_eq!(text("en", "Str_DoesNotExist"), "Str_DoesNotExist");
    assert_eq!(text("zz", "Str_DoesNotExist"), "Str_DoesNotExist");
    assert!(has_key("en", "Str_AppTitle"));
    assert!(!has_key("zz", "Str_AppTitle"));
    assert!(!has_key("en", "Str_DoesNotExist"));
}
