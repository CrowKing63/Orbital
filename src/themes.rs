use egui::{Color32, CornerRadius, Stroke, Visuals};
use windows::core::w;

use crate::config::Theme;

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub window_bg: Color32,
    pub bar: Color32,
    pub card: Color32,
    pub input: Color32,
    pub button: Color32,
    pub highest: Color32,
    pub action_row: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub on_accent: Color32,
    pub success: Color32,
    pub success_container: Color32,
    pub on_success_container: Color32,
    pub error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,
}

impl Palette {
    pub fn for_theme(theme: Theme) -> Self {
        let dark = resolved(theme) == Theme::Dark;
        if dark {
            Self {
                dark: true,
                window_bg: Color32::from_rgb(0x11, 0x13, 0x1B),
                bar: Color32::from_rgb(0x19, 0x1B, 0x23),
                card: Color32::from_rgb(0x1D, 0x1F, 0x27),
                input: Color32::from_rgb(0x0C, 0x0E, 0x16),
                button: Color32::from_rgb(0x28, 0x2A, 0x32),
                highest: Color32::from_rgb(0x32, 0x34, 0x3D),
                action_row: Color32::from_rgb(0x19, 0x1B, 0x23),
                border: Color32::from_rgb(0x43, 0x46, 0x55),
                text: Color32::from_rgb(0xE1, 0xE2, 0xED),
                text_secondary: Color32::from_rgb(0xC3, 0xC6, 0xD7),
                accent: Color32::from_rgb(0xC4, 0xB5, 0xFD),
                accent_text: Color32::from_rgb(0xC4, 0xB5, 0xFD),
                on_accent: Color32::from_rgb(0x21, 0x1A, 0x2E),
                success: Color32::from_rgb(0x4A, 0xDE, 0x80),
                success_container: Color32::from_rgb(0xDC, 0xFC, 0xE7),
                on_success_container: Color32::from_rgb(0x14, 0x53, 0x2D),
                error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
                error_container: Color32::from_rgb(0x93, 0x00, 0x0A),
                on_error_container: Color32::from_rgb(0xFF, 0xD9, 0xD6),
            }
        } else {
            Self {
                dark: false,
                window_bg: Color32::from_rgb(0xFA, 0xF8, 0xFF),
                bar: Color32::from_rgb(0xF3, 0xF3, 0xFE),
                card: Color32::from_rgb(0xED, 0xED, 0xF9),
                input: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                button: Color32::from_rgb(0xE7, 0xE7, 0xF3),
                highest: Color32::from_rgb(0xE1, 0xE2, 0xED),
                action_row: Color32::from_rgb(0xF3, 0xF3, 0xFE),
                border: Color32::from_rgb(0xC3, 0xC6, 0xD7),
                text: Color32::from_rgb(0x19, 0x1B, 0x23),
                text_secondary: Color32::from_rgb(0x43, 0x46, 0x55),
                accent: Color32::from_rgb(0xC4, 0xB5, 0xFD),
                accent_text: Color32::from_rgb(0x7C, 0x63, 0xC9),
                on_accent: Color32::from_rgb(0x21, 0x1A, 0x2E),
                success: Color32::from_rgb(0x15, 0x80, 0x3D),
                success_container: Color32::from_rgb(0xDC, 0xFC, 0xE7),
                on_success_container: Color32::from_rgb(0x14, 0x53, 0x2D),
                error: Color32::from_rgb(0xBA, 0x1A, 0x1A),
                error_container: Color32::from_rgb(0xFF, 0xD9, 0xD6),
                on_error_container: Color32::from_rgb(0x93, 0x00, 0x0A),
            }
        }
    }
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

pub fn apply(visuals: &mut Visuals, theme: Theme) {
    let pal = Palette::for_theme(theme);
    visuals.dark_mode = pal.dark;
    visuals.window_fill = pal.window_bg;
    visuals.panel_fill = pal.window_bg;
    visuals.override_text_color = Some(pal.text);
    visuals.selection.stroke.color = pal.accent;
    visuals.hyperlink_color = pal.accent_text;
    visuals.text_edit_bg_color = Some(pal.input);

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
    visuals.widgets.noninteractive.weak_bg_fill = pal.button;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.inactive.weak_bg_fill = pal.button;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.hovered.weak_bg_fill = pal.highest;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.active.weak_bg_fill = pal.highest;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.open.weak_bg_fill = pal.highest;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.active.bg_fill = pal.accent;
}

#[derive(Clone, Copy)]
pub struct PopupPalette {
    pub card_bg: Color32,
    pub border: Color32,
    pub glow: Color32,
    pub title_fg: Color32,
    pub body_fg: Color32,
    pub button_fg: Color32,
    pub button_hover_bg: Color32,
    pub button_pressed_bg: Color32,
    pub button_hover_fg: Color32,
    pub divider: Color32,
    pub error_fg: Color32,
}

pub fn popup_palette(theme: Theme) -> PopupPalette {
    let pal = Palette::for_theme(theme);
    let accent = pal.accent;
    let card_bg = if pal.dark {
        Color32::from_rgba_premultiplied(0x1D, 0x1F, 0x27, 0xE0)
    } else {
        Color32::from_rgba_premultiplied(0xFF, 0xFF, 0xFF, 0xEA)
    };
    PopupPalette {
        card_bg,
        border: Color32::from_rgba_unmultiplied_const(accent.r(), accent.g(), accent.b(), 0x99),
        glow: Color32::from_rgba_premultiplied(accent.r(), accent.g(), accent.b(), 0x59),
        title_fg: pal.accent_text,
        body_fg: pal.text,
        button_fg: pal.text,
        button_hover_bg: Color32::from_rgba_premultiplied(accent.r(), accent.g(), accent.b(), 0x30),
        button_pressed_bg: Color32::from_rgba_premultiplied(accent.r(), accent.g(), accent.b(), 0x40),
        button_hover_fg: pal.accent_text,
        divider: Color32::from_rgba_premultiplied(accent.r(), accent.g(), accent.b(), 0x66),
        error_fg: pal.error,
    }
}
