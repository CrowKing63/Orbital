use egui::{Color32, CornerRadius, Stroke, Visuals};
use windows::core::w;

use crate::config::Theme;

pub fn system_accent() -> Option<Color32> {
    let mut color = 0u32;
    let mut opaque = windows::core::BOOL(0);
    unsafe { windows::Win32::Graphics::Dwm::DwmGetColorizationColor(&mut color, &mut opaque) }
        .ok()?;
    let r = ((color >> 16) & 0xFF) as u8;
    let g = ((color >> 8) & 0xFF) as u8;
    let b = (color & 0xFF) as u8;
    Some(blend_white(r, g, b, 35))
}

pub fn blend_white(r: u8, g: u8, b: u8, percent: u32) -> Color32 {
    let p = percent.min(100) as u16;
    let mix = |channel: u8| -> u8 {
        ((channel as u16 * (100 - p) + 255 * p) / 100) as u8
    };
    Color32::from_rgb(mix(r), mix(g), mix(b))
}

pub fn resolved(theme: Theme) -> Theme {
    if theme != Theme::System {
        return theme;
    }
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };
    let path = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let mut key = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path, None, KEY_READ, &mut key) }.is_err() {
        return Theme::Dark;
    }
    let mut value = 1u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let result = unsafe {
        RegQueryValueExW(
            key,
            w!("AppsUseLightTheme"),
            None,
            None,
            Some(&mut value as *mut u32 as *mut u8),
            Some(&mut size),
        )
    };
    let _ = unsafe { RegCloseKey(key) };
    if result.is_err() {
        return Theme::Dark;
    }
    if value == 0 {
        Theme::Dark
    } else {
        Theme::Light
    }
}

pub fn apply(visuals: &mut Visuals, theme: Theme, accent: Option<Color32>) {
    let dark = resolved(theme) == Theme::Dark;
    let bg = if dark {
        Color32::from_rgb(0x20, 0x20, 0x20)
    } else {
        Color32::from_rgb(0xF3, 0xF3, 0xF3)
    };
    let panel = if dark {
        Color32::from_rgb(0x2A, 0x2A, 0x2A)
    } else {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    };
    let text = if dark {
        Color32::from_rgb(0xF3, 0xF3, 0xF3)
    } else {
        Color32::from_rgb(0x20, 0x20, 0x20)
    };
    visuals.dark_mode = dark;
    visuals.window_fill = panel;
    visuals.panel_fill = bg;
    visuals.override_text_color = Some(text);
    visuals.selection.stroke.color = accent.unwrap_or(Color32::from_rgb(0x60, 0xA5, 0xFA));
    visuals.hyperlink_color = visuals.selection.stroke.color;
    visuals.widgets.active.bg_fill = visuals.selection.stroke.color;
}

pub fn polish(visuals: &mut Visuals) {
    let (weak_fill, hover_fill, active_fill, stroke, hover_stroke, edit_bg) = if visuals.dark_mode {
        (
            Color32::from_rgb(0x30, 0x30, 0x30),
            Color32::from_rgb(0x39, 0x39, 0x39),
            Color32::from_rgb(0x47, 0x45, 0x52),
            Color32::from_rgb(0x3A, 0x3A, 0x3A),
            Color32::from_rgb(0x48, 0x48, 0x48),
            Color32::from_rgb(0x1B, 0x1B, 0x1B),
        )
    } else {
        (
            Color32::from_rgb(0xF5, 0xF5, 0xF5),
            Color32::from_rgb(0xEC, 0xEC, 0xEC),
            Color32::from_rgb(0xEE, 0xEA, 0xF6),
            Color32::from_rgb(0xE2, 0xE2, 0xE2),
            Color32::from_rgb(0xD4, 0xD4, 0xD4),
            Color32::from_rgb(0xFF, 0xFF, 0xFF),
        )
    };
    let radius = CornerRadius::same(6);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = radius;
    }
    visuals.widgets.inactive.weak_bg_fill = weak_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, stroke);
    visuals.widgets.hovered.weak_bg_fill = hover_fill;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, hover_stroke);
    visuals.widgets.active.weak_bg_fill = active_fill;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, hover_stroke);
    visuals.widgets.open.weak_bg_fill = hover_fill;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, hover_stroke);
    visuals.text_edit_bg_color = Some(edit_bg);
}
