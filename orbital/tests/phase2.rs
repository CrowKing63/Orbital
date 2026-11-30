use orbital::config::PopupPlacementMode;
use orbital::dpapi;
use orbital::llm::{self, LlmRequest};
use orbital::popup::{self, RectData};
use orbital::sounds::{self, SoundKind};
use orbital::themes::blend_white;

fn work(w: i32, h: i32) -> RectData {
    RectData { left: 0, top: 0, right: w, bottom: h }
}

#[test]
fn popup_placement_matches_csharp_expectations() {
    let pos = popup::calculate_position(
        PopupPlacementMode::BottomRight, (500, 500), None, None, work(1920, 1080), (300, 200));
    assert_eq!(pos, (1600, 860));

    let pos = popup::calculate_position(
        PopupPlacementMode::NearSelection, (100, 200), None, None, work(1920, 1080), (300, 200));
    assert_eq!(pos, (112, 212));

    let pos = popup::calculate_position(
        PopupPlacementMode::NearActionBar, (50, 60), None, None, work(1920, 1080), (300, 200));
    assert_eq!(pos, (62, 72));

    let pos = popup::clamp((950, 650), work(1000, 700), (200, 100));
    assert_eq!(pos, (796, 596));
}

#[test]
fn popup_selection_and_action_bar_paths() {
    let selection = RectData { left: 400, top: 300, right: 600, bottom: 320 };
    let pos = popup::calculate_position(
        PopupPlacementMode::NearSelection, (100, 200), Some(selection), None,
        work(1920, 1080), (300, 200));
    assert_eq!(pos, (400, 90));

    let bar = RectData { left: 100, top: 200, right: 500, bottom: 248 };
    let pos = popup::calculate_position(
        PopupPlacementMode::NearActionBar, (100, 200), None, Some(bar),
        work(1920, 1080), (300, 200));
    assert_eq!(pos, (100, 258));
}

#[test]
fn llm_request_shape() {
    assert_eq!(llm::endpoint("https://api.openai.com/v1/"), "https://api.openai.com/v1/chat/completions");
    let request = LlmRequest {
        base_url: "https://api.openai.com/v1".into(),
        api_key: "secret".into(),
        model: "gpt-4o-mini".into(),
        prompt: "Translate: hello".into(),
        system: Some("Clean".into()),
    };
    let body = llm::request_body(&request);
    assert_eq!(body["model"], "gpt-4o-mini");
    assert_eq!(body["max_tokens"], 2048);
    assert_eq!(body["messages"][0]["role"], "system");
    assert_eq!(body["messages"][1]["content"], "Translate: hello");
}

#[test]
fn dpapi_roundtrip() {
    let encoded = dpapi::protect("sk-test-value").unwrap();
    assert_ne!(encoded, "sk-test-value");
    assert_eq!(dpapi::unprotect(&encoded).unwrap(), "sk-test-value");
}

#[test]
fn wav_header_and_duration() {
    let wav = sounds::wav_bytes(SoundKind::Popup);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    let rate = u32::from_le_bytes(wav[24..28].try_into().unwrap());
    assert_eq!(rate, 44100);
    let data_len = u32::from_le_bytes(wav[40..44].try_into().unwrap());
    assert!(data_len > 3000 && data_len < 3200);
}

#[test]
fn accent_blend() {
    let color = blend_white(0x60, 0xA5, 0xFA, 35);
    let [r, g, b, _] = color.to_array();
    assert!(r > 0x60 && g > 0xA5 && b > 0xFA);
}
