use std::collections::HashMap;
use std::sync::OnceLock;

type Strings = HashMap<String, String>;

const EN_JSON: &str = include_str!("../assets/strings/en.json");
const KO_JSON: &str = include_str!("../assets/strings/ko.json");
const JA_JSON: &str = include_str!("../assets/strings/ja.json");
const ZH_JSON: &str = include_str!("../assets/strings/zh.json");
const ES_JSON: &str = include_str!("../assets/strings/es.json");
const FR_JSON: &str = include_str!("../assets/strings/fr.json");
const DE_JSON: &str = include_str!("../assets/strings/de.json");
const PT_JSON: &str = include_str!("../assets/strings/pt.json");
const RU_JSON: &str = include_str!("../assets/strings/ru.json");
const IT_JSON: &str = include_str!("../assets/strings/it.json");

static EN: OnceLock<Strings> = OnceLock::new();
static KO: OnceLock<Strings> = OnceLock::new();
static JA: OnceLock<Strings> = OnceLock::new();
static ZH: OnceLock<Strings> = OnceLock::new();
static ES: OnceLock<Strings> = OnceLock::new();
static FR: OnceLock<Strings> = OnceLock::new();
static DE: OnceLock<Strings> = OnceLock::new();
static PT: OnceLock<Strings> = OnceLock::new();
static RU: OnceLock<Strings> = OnceLock::new();
static IT: OnceLock<Strings> = OnceLock::new();

pub fn supported_locales() -> &'static [&'static str] {
    &["en", "ko", "ja", "zh", "es", "fr", "de", "pt", "ru", "it"]
}

fn table(locale: &str) -> Option<&'static Strings> {
    let (json, cell): (&str, &'static OnceLock<Strings>) = match locale {
        "en" => (EN_JSON, &EN),
        "ko" => (KO_JSON, &KO),
        "ja" => (JA_JSON, &JA),
        "zh" => (ZH_JSON, &ZH),
        "es" => (ES_JSON, &ES),
        "fr" => (FR_JSON, &FR),
        "de" => (DE_JSON, &DE),
        "pt" => (PT_JSON, &PT),
        "ru" => (RU_JSON, &RU),
        "it" => (IT_JSON, &IT),
        _ => return None,
    };
    Some(cell.get_or_init(|| serde_json::from_str(json).expect("embedded strings JSON must be valid")))
}

pub fn has_key(locale: &str, key: &str) -> bool {
    table(locale).is_some_and(|strings| strings.contains_key(key))
}

pub fn text(locale: &str, key: &str) -> String {
    table(locale)
        .and_then(|strings| strings.get(key))
        .or_else(|| table("en").and_then(|strings| strings.get(key)))
        .cloned()
        .unwrap_or_else(|| key.to_string())
}
