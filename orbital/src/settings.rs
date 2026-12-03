use egui::{
    Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Key, Layout,
    RichText, Sense, Stroke, TextEdit, UiBuilder, ViewportBuilder, Widget,
};

use crate::config::{
    self, ActionProfile, AppSettings, ButtonDisplayMode, PopupPlacementMode, QuickActionConfig,
    QuickActionKind, Theme,
};

use crate::{i18n, themes};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const HEADER_H: f32 = 56.0;

const FOOTER_H: f32 = 64.0;

const CONTENT_PAD: f32 = 20.0;

const SIDEBAR_W: f32 = 180.0;

const SIDE_GAP: f32 = 16.0;

#[derive(Clone, Copy, PartialEq)]
enum StatusKind {
    None,
    Success,
    Error,
}

fn build_visuals(theme: Theme) -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();
    themes::apply(&mut visuals, theme);
    visuals
}

pub fn run() -> i32 {
    let (settings, _) = config::load();
    let mut app = SettingsApp::new(settings);
    let options = eframe::NativeOptions {
        centered: true,
        viewport: ViewportBuilder::default()
            .with_title("Orbital Settings")
            .with_inner_size(egui::vec2(700.0 + SIDEBAR_W, 560.0))
            .with_min_inner_size(egui::vec2(560.0, 560.0)),
        ..Default::default()
    };
    let exit_code = std::sync::Arc::new(std::sync::Mutex::new(0i32));
    let captured = exit_code.clone();
    let _ = eframe::run_native(
        "Orbital",
        options,
        Box::new(move |cc: &eframe::CreationContext<'_>| {
            let mut fonts = FontDefinitions::default();
            if let Ok(data) = std::fs::read(r"C:\Windows\Fonts\segmdl2.ttf") {
                fonts.font_data.insert(
                    "segmdl2".to_string(),
                    std::sync::Arc::new(FontData::from_owned(data)),
                );
                fonts
                    .families
                    .insert(FontFamily::Name("MDL2".into()), vec!["segmdl2".to_string()]);
            }
            cc.egui_ctx.set_fonts(fonts);
            cc.egui_ctx.set_visuals(build_visuals(app.settings.theme));
            for theme in [egui::Theme::Dark, egui::Theme::Light] {
                cc.egui_ctx.style_mut_of(theme, |style| {
                    style.spacing.scroll.floating = false;
                    style.spacing.scroll.floating_width = 6.0;
                    style.spacing.scroll.dormant_background_opacity = 0.0;
                    style.spacing.scroll.dormant_handle_opacity = 0.55;
                    style.spacing.scroll.active_handle_opacity = 0.85;
                });
            }
            app.exit_code = captured;
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    );
    let code = *exit_code.lock().unwrap();
    code
}

struct SettingsApp {
    settings: AppSettings,
    api_key_input: String,
    key_configured: bool,
    capturing_hotkey: bool,
    status: String,
    status_kind: StatusKind,
    status_time: Option<std::time::Instant>,
    pack_path: String,
    new_action_name: String,
    exit_code: std::sync::Arc<std::sync::Mutex<i32>>,
    applied_theme: Theme,
    pal: themes::Palette,
    active_section: usize,
}

impl SettingsApp {
    fn new(settings: AppSettings) -> Self {
        let key_configured = !settings.encrypted_api_key.is_empty();
        let pal = themes::Palette::for_theme(settings.theme);
        let applied_theme = settings.theme;
        Self {
            settings,
            api_key_input: String::new(),
            key_configured,
            capturing_hotkey: false,
            status: String::new(),
            status_kind: StatusKind::None,
            status_time: None,
            pack_path: String::new(),
            new_action_name: String::new(),
            exit_code: std::sync::Arc::new(std::sync::Mutex::new(0)),
            applied_theme,
            pal,
            active_section: 0,
        }
    }
    fn set_status(&mut self, kind: StatusKind, text: String) {
        if text.is_empty() {
            self.status_kind = StatusKind::None;
            self.status_time = None;
            self.status.clear();
        } else {
            self.status_kind = kind;
            self.status_time = if kind == StatusKind::Success {
                Some(std::time::Instant::now())
            } else {
                None
            };
            self.status = text;
        }
    }
    fn save(&mut self) {
        if !self.api_key_input.is_empty() {
            match crate::dpapi::protect(&self.api_key_input) {
                Ok(encoded) => self.settings.encrypted_api_key = encoded,
                Err(e) => {
                    self.set_status(StatusKind::Error, format!("API key encryption failed: {e}"));
                    return;
                }
            }
        }
        config::normalize(&mut self.settings);
        if let Err(e) = config::save(&self.settings) {
            self.set_status(StatusKind::Error, format!("Save failed: {e}"));
            return;
        }
        if let Err(e) = config::apply_startup(self.settings.run_at_startup) {
            self.set_status(
                StatusKind::Error,
                format!("Settings saved; startup toggle failed: {e}"),
            );
            return;
        }
        self.key_configured = !self.settings.encrypted_api_key.is_empty();
        self.set_status(StatusKind::Success, "Settings saved".into());
        self.api_key_input.clear();
    }
    fn hotkey_label(&self) -> String {
        let modifiers = self.settings.hotkey_modifiers;
        let mut parts = Vec::new();
        if modifiers & 0x02 != 0 {
            parts.push("Ctrl");
        }
        if modifiers & 0x01 != 0 {
            parts.push("Alt");
        }
        if modifiers & 0x04 != 0 {
            parts.push("Shift");
        }
        parts.push(vk_label(self.settings.hotkey_virtual_key));
        parts.join(" + ")
    }
    fn status_color(&self) -> Color32 {
        match self.status_kind {
            StatusKind::Success => self.pal.success,
            StatusKind::Error => self.pal.error,
            StatusKind::None => Color32::TRANSPARENT,
        }
    }
    fn draw_title_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let locale = self.settings.language.clone();
        let exit_label = i18n::text(&locale, "Str_TrayExit");
        let github_label = i18n::text(&locale, "Str_GitHubLink");
        let pal = self.pal;
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let (_, dot_rect) = ui.allocate_space(egui::vec2(26.0, 26.0));
            ui.painter()
                .circle_filled(dot_rect.center(), 13.0, pal.accent);
            ui.add_space(8.0);
            ui.label(
                RichText::new("Orbital Settings")
                    .size(18.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(6.0);
            let version_galley = ui.painter().layout_no_wrap(
                format!("v{VERSION}"),
                FontId::new(11.0, FontFamily::Monospace),
                pal.text_secondary,
            );
            let version_size = version_galley.size();
            let (_, version_rect) = ui.allocate_space(egui::vec2(version_size.x + 16.0, 20.0));
            ui.painter()
                .rect_filled(version_rect, CornerRadius::same(10), pal.button);
            ui.painter().rect_stroke(
                version_rect,
                CornerRadius::same(10),
                Stroke::new(1.0, pal.border),
                egui::epaint::StrokeKind::Middle,
            );
            let version_pos = egui::pos2(
                version_rect.center().x - version_galley.size().x / 2.0,
                version_rect.center().y - version_galley.size().y / 2.0,
            );
            ui.painter()
                .galley(version_pos, version_galley, self.pal.text_secondary);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let exit_resp = ui.add(
                    egui::Button::new(RichText::new(exit_label).size(13.0).color(pal.text))
                        .fill(pal.button)
                        .corner_radius(CornerRadius::same(18))
                        .min_size(egui::vec2(70.0, 32.0))
                        .stroke(Stroke::new(1.0, pal.border)),
                );
                if exit_resp.clicked() {
                    *self.exit_code.lock().unwrap() = 42;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                ui.add_space(6.0);
                ui.hyperlink_to(
                    RichText::new(github_label)
                        .size(13.0)
                        .color(pal.accent_text),
                    "https://github.com/CrowKing63/Orbital",
                );
            });
        });
    }
    fn draw_footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let locale = self.settings.language.clone();
        let save_label = i18n::text(&locale, "Str_Save");
        let cancel_label = i18n::text(&locale, "Str_Cancel");
        let pal = self.pal;
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if !self.status.is_empty() {
                let status_color = self.status_color();
                if self.status_kind == StatusKind::Success {
                    let galley = ui.painter().layout_no_wrap(
                        "\u{E73E}".to_string(),
                        FontId::new(14.0, FontFamily::Name("MDL2".into())),
                        status_color,
                    );
                    let (_, icon_rect) = ui.allocate_space(egui::vec2(14.0, 14.0));
                    let icon_pos = egui::pos2(
                        icon_rect.left(),
                        icon_rect.center().y - galley.size().y / 2.0,
                    );
                    ui.painter()
                        .galley(icon_pos, galley, self.pal.text_secondary);
                    ui.add_space(6.0);
                }
                ui.label(
                    RichText::new(self.status.clone())
                        .size(12.0)
                        .color(status_color),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let save_resp = ui.add(
                    egui::Button::new(
                        RichText::new(save_label)
                            .strong()
                            .size(13.0)
                            .color(pal.on_accent),
                    )
                    .fill(pal.accent)
                    .corner_radius(CornerRadius::same(18))
                    .min_size(egui::vec2(92.0, 36.0)),
                );
                if save_resp.clicked() {
                    self.save();
                }
                ui.add_space(6.0);
                let cancel_resp = ui.add(
                    egui::Button::new(RichText::new(cancel_label).size(13.0).color(pal.text))
                        .fill(pal.button)
                        .corner_radius(CornerRadius::same(18))
                        .min_size(egui::vec2(80.0, 36.0))
                        .stroke(Stroke::new(1.0, pal.border)),
                );
                if cancel_resp.clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
    fn section_titles(&self) -> Vec<String> {
        let locale = self.settings.language.clone();
        vec![
            i18n::text(&locale, "Str_ApiSettings"),
            i18n::text(&locale, "Str_Appearance"),
            i18n::text(&locale, "Str_General"),
            i18n::text(&locale, "Str_ResultPopup"),
            i18n::text(&locale, "Str_QuickActions"),
            i18n::text(&locale, "Str_AiActions"),
            i18n::text(&locale, "Str_ActionPack"),
        ]
    }
    fn draw_sidebar(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let titles = self.section_titles();
        ui.add_space(14.0);
        for (index, title) in titles.iter().enumerate() {
            let active = index == self.active_section;
            let item_h = 36.0;
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), item_h), Sense::click());
            let hovered = resp.hovered();
            if active || hovered {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(8), pal.button);
            }
            if active {
                let bar_rect = egui::Rect::from_min_size(
                    rect.min + egui::vec2(0.0, 7.0),
                    egui::vec2(3.0, item_h - 14.0),
                );
                ui.painter()
                    .rect_filled(bar_rect, CornerRadius::same(2), pal.accent);
            }
            let text_color = if active || hovered {
                pal.text
            } else {
                pal.text_secondary
            };
            let galley = ui.painter().layout_no_wrap(
                title.clone(),
                FontId::new(13.0, FontFamily::Proportional),
                text_color,
            );
            ui.painter().galley(
                egui::pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0),
                galley,
                pal.window_bg,
            );
            if resp.clicked() {
                self.active_section = index;
            }
            ui.add_space(4.0);
        }
    }
    fn draw_api(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        let pal = self.pal;
        let preset_idx = config::API_PRESETS.iter().position(|(_, url)| {
            self.settings.api_base_url.trim_end_matches('/') == *url
        });
        section_card(ui, &pal, t("Str_ApiSettings"), |ui| {
            form_row(ui, &pal, t("Str_Provider"), |ui| {
                egui::ComboBox::from_id_salt("api_base_url")
                    .width(ui.available_width())
                    .height(420.0)
                    .selected_text(preset_idx.map_or_else(
                        || t("Str_ProviderCustom").to_string(),
                        |i| config::API_PRESETS[i].0.to_string(),
                    ))
                    .show_ui(ui, |ui| {
                        for (name, url) in config::API_PRESETS.iter() {
                            ui.selectable_value(
                                &mut self.settings.api_base_url,
                                (*url).to_string(),
                                name.to_string(),
                            );
                        }
                        let custom_resp = ui.selectable_label(
                            preset_idx.is_none(),
                            t("Str_ProviderCustom"),
                        );
                        if custom_resp.clicked() && preset_idx.is_some() {
                            self.settings.api_base_url.clear();
                        }
                    });
            });
            form_row(ui, &pal, t("Str_ApiBaseUrl"), |ui| {
                TextEdit::singleline(&mut self.settings.api_base_url)
                    .font(FontId::new(12.0, FontFamily::Monospace))
                    .desired_width(f32::INFINITY)
                    .ui(ui);
            });
            form_row(ui, &pal, t("Str_Model"), |ui| {
                TextEdit::singleline(&mut self.settings.model_name)
                    .font(FontId::new(12.0, FontFamily::Monospace))
                    .desired_width(f32::INFINITY)
                    .ui(ui);
            });
            form_row(ui, &pal, t("Str_ApiKey"), |ui| {
                if self.key_configured {
                    let icon_galley = ui.painter().layout_no_wrap(
                        "\u{E73E}".to_string(),
                        FontId::new(13.0, FontFamily::Name("MDL2".into())),
                        pal.on_success_container,
                    );
                    let text_galley = ui.painter().layout_no_wrap(
                        "set".to_string(),
                        FontId::new(11.0, FontFamily::Proportional),
                        pal.on_success_container,
                    );
                    let width = icon_galley.size().x + 4.0 + text_galley.size().x + 16.0;
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 20.0), Sense::hover());
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(10), pal.success_container);
                    let icon_pos = egui::pos2(
                        rect.left() + 8.0,
                        rect.center().y - icon_galley.size().y / 2.0,
                    );
                    ui.painter()
                        .galley(icon_pos, icon_galley.clone(), pal.text_secondary);
                    let text_pos = egui::pos2(
                        icon_pos.x + icon_galley.size().x + 4.0,
                        rect.center().y - text_galley.size().y / 2.0,
                    );
                    ui.painter()
                        .galley(text_pos, text_galley, self.pal.text_secondary);
                    ui.add_space(4.0);
                }
                TextEdit::singleline(&mut self.api_key_input)
                    .font(FontId::new(12.0, FontFamily::Monospace))
                    .password(true)
                    .desired_width(f32::INFINITY)
                    .ui(ui);
            });
        });
    }
    fn draw_appearance(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        let pal = self.pal;
        section_card(ui, &pal, t("Str_Appearance"), |ui| {
            form_row(ui, &pal, t("Str_Theme"), |ui| {
                let options = vec![
                    (Theme::System, t("Str_ThemeSystem")),
                    (Theme::Light, t("Str_ThemeLight")),
                    (Theme::Dark, t("Str_ThemeDark")),
                ];
                draw_segmented(ui, &pal, options, &mut self.settings.theme);
            });
            form_row(ui, &pal, t("Str_Language"), |ui| {
                let current_label = language_label(&self.settings.language).to_string();
                egui::ComboBox::from_id_salt("language")
                    .width(ui.available_width())
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        for code in ["en", "de", "fr", "es", "it", "pt", "ru", "ja", "ko", "zh"] {
                            ui.selectable_value(
                                &mut self.settings.language,
                                code.to_string(),
                                language_label(code),
                            );
                        }
                    });
            });
            form_row(ui, &pal, t("Str_IconButtons"), |ui| {
                let _ = toggle(
                    &pal,
                    ui,
                    &mut self.settings.overlay_icon_only,
                    t("Str_IconButtonsTooltip").to_string(),
                );
            });
        });
    }
    fn draw_behavior(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        let pal = self.pal;
        section_card(ui, &pal, t("Str_General"), |ui| {
            form_row(ui, &pal, t("Str_RunAtStartup"), |ui| {
                let _ = toggle(
                    &pal,
                    ui,
                    &mut self.settings.run_at_startup,
                    t("Str_RunAtStartup").to_string(),
                );
            });
            form_row(ui, &pal, t("Str_EnableSoundEffects"), |ui| {
                let _ = toggle(
                    &pal,
                    ui,
                    &mut self.settings.sound_enabled,
                    t("Str_EnableSoundEffects").to_string(),
                );
            });
            ui.add_space(4.0);
            let separator_rect = ui.available_rect_before_wrap();
            ui.painter().line_segment(
                [separator_rect.left_top(), separator_rect.right_top()],
                Stroke::new(1.0, pal.border),
            );
            ui.add_space(10.0);
            ui.label(
                RichText::new(t("Str_PopupTriggers"))
                    .size(13.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(8.0);
            form_row(ui, &pal, t("Str_TriggerDrag"), |ui| {
                let _ = toggle(
                    &pal,
                    ui,
                    &mut self.settings.enable_drag_trigger,
                    t("Str_TriggerDrag").to_string(),
                );
            });
            form_row(ui, &pal, t("Str_TriggerDoubleClick"), |ui| {
                let _ = toggle(
                    &pal,
                    ui,
                    &mut self.settings.enable_double_click_trigger,
                    t("Str_TriggerDoubleClick").to_string(),
                );
            });
            form_row(ui, &pal, t("Str_TriggerLongPress"), |ui| {
                let _ = toggle(
                    &pal,
                    ui,
                    &mut self.settings.enable_long_press_trigger,
                    t("Str_TriggerLongPress").to_string(),
                );
            });
            form_row(ui, &pal, t("Str_TriggerKeyboard"), |ui| {
                let _ = toggle(
                    &pal,
                    ui,
                    &mut self.settings.enable_keyboard_selection_trigger,
                    t("Str_TriggerKeyboard").to_string(),
                );
            });
            ui.add_space(4.0);
            form_row(ui, &pal, t("Str_KeyboardShortcut"), |ui| {
                let capturing = self.capturing_hotkey;
                let hotkey_text = if capturing {
                    "Press a key…".to_string()
                } else {
                    self.hotkey_label()
                };
                let font_color = if capturing { pal.on_accent } else { pal.text };
                let clear_resp = ui.add(
                    egui::Button::new(RichText::new(t("Str_Clear")).size(13.0).color(pal.text))
                        .fill(pal.button)
                        .corner_radius(CornerRadius::same(18))
                        .stroke(Stroke::new(1.0, pal.border))
                        .min_size(egui::vec2(70.0, 36.0)),
                );
                if clear_resp.clicked() {
                    self.settings.hotkey_modifiers = 0;
                    self.settings.hotkey_virtual_key = 0;
                    self.capturing_hotkey = false;
                }
                ui.add_space(6.0);
                let resp = ui.add(
                    egui::Button::new(
                        RichText::new(hotkey_text)
                            .family(FontFamily::Monospace)
                            .size(13.0)
                            .color(font_color),
                    )
                    .fill(if capturing { pal.accent } else { pal.input })
                    .corner_radius(CornerRadius::same(18))
                    .stroke(Stroke::new(1.0, pal.border))
                    .min_size(egui::vec2(150.0, 36.0)),
                );
                if resp.clicked() {
                    self.capturing_hotkey = true;
                }
                let _ = resp.on_hover_text(t("Str_HotkeyKeyboxTooltip"));
            });
        });
    }
    fn draw_popup(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        let pal = self.pal;
        section_card(ui, &pal, t("Str_ResultPopup"), |ui| {
            form_row(ui, &pal, t("Str_PopupPosition"), |ui| {
                let current = match self.settings.popup_placement {
                    PopupPlacementMode::BottomRight => t("Str_PopupPositionBottomRight"),
                    PopupPlacementMode::NearCursor => t("Str_PopupPositionNearCursor"),
                    PopupPlacementMode::NearSelection => t("Str_PopupPositionNearSelection"),
                    PopupPlacementMode::NearActionBar => t("Str_PopupPositionNearActionBar"),
                };
                egui::ComboBox::from_id_salt("popup_position")
                    .width(ui.available_width())
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.settings.popup_placement,
                            PopupPlacementMode::BottomRight,
                            t("Str_PopupPositionBottomRight"),
                        );
                        ui.selectable_value(
                            &mut self.settings.popup_placement,
                            PopupPlacementMode::NearCursor,
                            t("Str_PopupPositionNearCursor"),
                        );
                        ui.selectable_value(
                            &mut self.settings.popup_placement,
                            PopupPlacementMode::NearSelection,
                            t("Str_PopupPositionNearSelection"),
                        );
                        ui.selectable_value(
                            &mut self.settings.popup_placement,
                            PopupPlacementMode::NearActionBar,
                            t("Str_PopupPositionNearActionBar"),
                        );
                    });
            });
            form_row(ui, &pal, t("Str_PopupAutoClose"), |ui| {
                let _ = toggle(
                    &pal,
                    ui,
                    &mut self.settings.popup_auto_close_enabled,
                    t("Str_PopupAutoClose").to_string(),
                );
            });
            let enabled = self.settings.popup_auto_close_enabled;
            form_row(ui, &pal, t("Str_PopupAutoCloseSeconds"), |ui| {
                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                    let slider =
                        egui::Slider::new(&mut self.settings.popup_auto_close_seconds, 1..=120);
                    if enabled {
                        let _ = ui.add(slider);
                    } else {
                        let _ = ui.add_enabled(false, slider);
                    }
                    ui.add_space(8.0);
                    let badge = format!("{}s", self.settings.popup_auto_close_seconds);
                    let badge_galley = ui.painter().layout_no_wrap(
                        badge,
                        FontId::new(12.0, FontFamily::Monospace),
                        pal.text,
                    );
                    let (_id, badge_rect) =
                        ui.allocate_space(egui::vec2(badge_galley.size().x + 16.0, 24.0));
                    ui.painter()
                        .rect_filled(badge_rect, CornerRadius::same(4), pal.input);
                    ui.painter().rect_stroke(
                        badge_rect,
                        CornerRadius::same(4),
                        Stroke::new(1.0, pal.border),
                        egui::epaint::StrokeKind::Middle,
                    );
                    let badge_pos = egui::pos2(
                        badge_rect.center().x - badge_galley.size().x / 2.0,
                        badge_rect.center().y - badge_galley.size().y / 2.0,
                    );
                    ui.painter()
                        .galley(badge_pos, badge_galley, self.pal.text_secondary);
                });
            });
        });
    }
    fn draw_quick_actions(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        let pal = self.pal;

        section_card(ui, &pal, t("Str_QuickActions"), |ui| {
            for quick in &mut self.settings.quick_actions {
                draw_quick_row(ui, &pal, quick, &t);
                ui.add_space(8.0);
            }
        });
    }

    fn draw_ai_actions(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        let pal = self.pal;

        section_card(ui, &pal, t("Str_AiActions"), |ui| {
            ui.scope(|ui| {
                ui.set_max_height(FORM_ROW_H);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(    
                    RichText::new(t("Str_NewAction"))    
                        .size(13.0)    
                        .color(pal.text_secondary),    
                );    
                ui.add_space(8.0);    
                TextEdit::singleline(&mut self.new_action_name)    
                    .font(FontId::new(13.0, FontFamily::Proportional))    
                    .desired_width(180.0)    
                    .ui(ui);    
                ui.add_space(6.0);    
                let add_resp = ui.add(    
                    egui::Button::new(RichText::new(t("Str_AddAction")).size(13.0).color(pal.text))    
                        .fill(pal.button)    
                        .corner_radius(CornerRadius::same(18))    
                        .stroke(Stroke::new(1.0, pal.border))    
                        .min_size(egui::vec2(84.0, 36.0)),    
                );    
                if add_resp.clicked() {    
                    let name = self.new_action_name.trim().to_string();    
                    if name.is_empty() {    
                        let locale = self.settings.language.clone();    
                        self.set_status(    
                            StatusKind::Error,    
                            i18n::text(&locale, "Str_ButtonNameRequired"),    
                        );    
                    } else if self    
                        .settings    
                        .actions    
                        .iter()    
                        .any(|a| a.name.eq_ignore_ascii_case(&name))    
                    {    
                        self.set_status(StatusKind::Error, "Duplicate action name".into());    
                    } else {    
                        self.settings.actions.push(ActionProfile {    
                            name: name.clone(),    
                            icon: String::new(),    
                            prompt_format: "{text}".into(),    
                            result_action: "Popup".into(),    
                            requires_selection: None,    
                            display_mode: ButtonDisplayMode::TextAndIcon,    
                            clean_output: false,    
                        });    
                        self.new_action_name.clear();    
                    }    
                }    
                });
            });
            ui.add_space(10.0);
            let mut move_up: Option<usize> = None;
            let mut move_down: Option<usize> = None;
            let mut remove: Option<usize> = None;
            let count = self.settings.actions.len();
            for index in 0..count {
                draw_action_row(
                    ui,
                    &pal,
                    self,
                    index,
                    &t,
                    &mut move_up,
                    &mut move_down,
                    &mut remove,
                );
                ui.add_space(8.0);
            }
            if let Some(i) = move_up {
                if i > 0 && i < self.settings.actions.len() {
                    self.settings.actions.swap(i, i - 1);
                }
            }
            if let Some(i) = move_down {
                if i + 1 < self.settings.actions.len() {
                    self.settings.actions.swap(i, i + 1);
                }
            }
            if let Some(i) = remove {
                if i < self.settings.actions.len() {
                    self.settings.actions.remove(i);
                }
            }
        });
    }

    fn draw_action_pack(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        let pal = self.pal;

        section_card(ui, &pal, t("Str_ActionPack"), |ui| {
            form_row(ui, &pal, t("Str_ActionPack"), |ui| {
                TextEdit::singleline(&mut self.pack_path)
                    .font(FontId::new(11.0, FontFamily::Monospace))
                    .desired_width(f32::INFINITY)
                    .ui(ui);
            });
            ui.scope(|ui| {
                ui.set_max_height(FORM_ROW_H);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let replace_resp = ui.add(    
                    egui::Button::new(    
                        RichText::new(format!("{} (replace)", t("Str_Import")))    
                            .size(13.0)    
                            .color(pal.text),    
                    )    
                    .fill(pal.button)    
                    .corner_radius(CornerRadius::same(18))    
                    .stroke(Stroke::new(1.0, pal.border))    
                    .min_size(egui::vec2(96.0, 36.0)),    
                );    
                if replace_resp.clicked() {    
                    self.import_pack(true);    
                }    
                let merge_resp = ui.add(    
                    egui::Button::new(    
                        RichText::new(format!("{} (merge)", t("Str_Import")))    
                            .size(13.0)    
                            .color(pal.text),    
                    )    
                    .fill(pal.button)    
                    .corner_radius(CornerRadius::same(18))    
                    .stroke(Stroke::new(1.0, pal.border))    
                    .min_size(egui::vec2(92.0, 36.0)),    
                );    
                if merge_resp.clicked() {    
                    self.import_pack(false);    
                }    
                let export_resp = ui.add(    
                    egui::Button::new(RichText::new(t("Str_Export")).size(13.0).color(pal.text))    
                        .fill(pal.button)    
                        .corner_radius(CornerRadius::same(18))    
                        .stroke(Stroke::new(1.0, pal.border))    
                        .min_size(egui::vec2(68.0, 36.0)),    
                );    
                if export_resp.clicked() {    
                    self.export_pack();    
                }    
                });
            });
        });
    }
    fn export_pack(&mut self) {
        if self.pack_path.trim().is_empty() {
            self.set_status(StatusKind::Error, "Action pack path is required".into());
            return;
        }
        match std::fs::write(&self.pack_path, config::export_actions(&self.settings)) {
            Ok(()) => self.set_status(StatusKind::Success, "Action pack exported".into()),
            Err(e) => self.set_status(StatusKind::Error, format!("Export failed: {e}")),
        }
    }
    fn import_pack(&mut self, replace: bool) {
        if self.pack_path.trim().is_empty() {
            self.set_status(StatusKind::Error, "Action pack path is required".into());
            return;
        }
        match std::fs::read_to_string(&self.pack_path) {
            Ok(json) => match config::import_actions(&json, replace, &mut self.settings) {
                Ok(()) => self.set_status(
                    StatusKind::Success,
                    if replace {
                        "Action pack imported (replace)".into()
                    } else {
                        "Action pack imported (merge)".into()
                    },
                ),
                Err(e) => self.set_status(StatusKind::Error, e),
            },
            Err(e) => self.set_status(StatusKind::Error, format!("Import failed: {e}")),
        }
    }
}

fn section_card(
    ui: &mut egui::Ui,
    pal: &themes::Palette,
    title: String,
    add: impl FnOnce(&mut egui::Ui),
) {
    ui.add_space(14.0);
    egui::Frame::group(ui.style())
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(20, 20))
        .outer_margin(egui::Margin::symmetric(0, 0))
        .show(ui, |ui| {
            let avail = ui.available_rect_before_wrap();
            ui.set_width(avail.width());
            ui.label(
                RichText::new(title.clone())
                    .size(15.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(5.0);
            let sep_rect = ui.available_rect_before_wrap();
            ui.painter().line_segment(
                [sep_rect.left_top(), sep_rect.right_top()],
                Stroke::new(1.0, pal.border),
            );
            ui.add_space(10.0);
            add(ui);
        });
}

const FORM_ROW_H: f32 = 40.0;

fn form_row(
    ui: &mut egui::Ui,
    pal: &themes::Palette,
    text: String,
    add: impl FnOnce(&mut egui::Ui),
) {
    ui.scope(|ui| {
        ui.set_max_height(FORM_ROW_H);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new(text).size(13.0).color(pal.text_secondary));
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                add(ui);
            });
        });
    });
    ui.add_space(10.0);
}

fn toggle(
    pal: &themes::Palette,
    ui: &mut egui::Ui,
    value: &mut bool,
    tooltip: String,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(40.0, 24.0), Sense::click());
    let on = *value;
    let hovered = resp.hovered();
    let fill = if on {
        pal.accent
    } else if hovered {
        pal.button
    } else {
        pal.highest
    };
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    if !on {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(12),
            Stroke::new(1.0, pal.border),
            egui::epaint::StrokeKind::Middle,
        );
    }
    let knob_w = 16.0;
    let knob_x = if on {
        rect.right() - 6.0 - knob_w / 2.0
    } else {
        rect.left() + 6.0 + knob_w / 2.0
    };
    let knob_center = egui::pos2(knob_x, rect.center().y);
    ui.painter().circle_filled(
        knob_center,
        knob_w / 2.0,
        if on {
            Color32::WHITE
        } else {
            pal.text_secondary
        },
    );
    if resp.clicked() {
        *value = !on;
    }
    resp.on_hover_text(tooltip)
}

fn mini_toggle(
    pal: &themes::Palette,
    ui: &mut egui::Ui,
    value: &mut bool,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 20.0), Sense::click());
    let on = *value;
    let hovered = resp.hovered();
    let fill = if on {
        pal.accent
    } else if hovered {
        pal.button
    } else {
        pal.highest
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    if !on {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0, pal.border),
            egui::epaint::StrokeKind::Middle,
        );
    }
    let knob_w = 12.0;
    let knob_x = if on {
        rect.right() - 4.0 - knob_w / 2.0
    } else {
        rect.left() + 4.0 + knob_w / 2.0
    };
    let knob_center = egui::pos2(knob_x, rect.center().y);
    ui.painter().circle_filled(
        knob_center,
        knob_w / 2.0,
        if on {
            Color32::WHITE
        } else {
            pal.text_secondary
        },
    );
    if resp.clicked() {
        *value = !on;
    }
    resp.on_hover_text(tooltip)
}

fn draw_quick_row(
    ui: &mut egui::Ui,
    pal: &themes::Palette,
    quick: &mut QuickActionConfig,
    t: &dyn Fn(&str) -> String,
) {
    let (name_key, desc_key): (&str, &str) = match quick.kind {
        QuickActionKind::DirectCopy => ("Str_QuickCopy", "Str_ActionDirectCopyTooltip"),
        QuickActionKind::Cut => ("Str_QuickCut", "Str_ActionCutTooltip"),
        QuickActionKind::Paste => ("Str_QuickPaste", "Str_ActionPasteTooltip"),
        QuickActionKind::SelectAll => ("Str_QuickSelectAll", "Str_ActionSelectAllTooltip"),
        QuickActionKind::Browser => ("Str_QuickSearch", "Str_ActionBrowserTooltip"),
        QuickActionKind::SimulateKey => ("Str_ActionSimulateKey", "Str_QuickSimulateKeyDesc"),
    };
    ui.scope(|ui| {
        ui.set_max_height(FORM_ROW_H);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new(t(name_key)).size(13.0).color(pal.text));
            ui.add_space(12.0);
            ui.label(RichText::new(t(desc_key)).size(11.0).color(pal.text_secondary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                draw_quick_row_controls(ui, pal, quick, t, name_key);
            });
        });
    });
}

fn draw_quick_row_controls(
    ui: &mut egui::Ui,
    pal: &themes::Palette,
    quick: &mut QuickActionConfig,
    t: &dyn Fn(&str) -> String,
    name_key: &str,
) {
    let _ = toggle(pal, ui, &mut quick.enabled, t(name_key));
    if quick.kind == QuickActionKind::SimulateKey {
        egui::ComboBox::from_id_salt("quick_simulate_key")
            .width(120.0)
            .selected_text(quick.key_name.clone())
            .show_ui(ui, |ui| {
                for key in ["Enter", "Space", "Delete", "Backspace", "Escape", "Tab"] {
                    ui.selectable_value(&mut quick.key_name, key.to_string(), key);
                }
            });
    }
}

fn draw_segmented(
    ui: &mut egui::Ui,
    pal: &themes::Palette,
    options: Vec<(Theme, String)>,
    current: &mut Theme,
) {
    let text_size = 12.0;
    let mut segment_sizes = Vec::new();
    for (_, label) in &options {
        let galley = ui.painter().layout_no_wrap(
            label.clone(),
            FontId::new(text_size, FontFamily::Proportional),
            pal.text_secondary,
        );
        segment_sizes.push(egui::vec2(galley.size().x + 26.0, 28.0));
    }
    let gap = 4.0;
    let total_w = segment_sizes.iter().map(|s| s.x).sum::<f32>() + gap * (options.len() + 1) as f32;
    let (_id, rect) = ui.allocate_space(egui::vec2(total_w, 36.0));
    ui.painter()
        .rect_filled(rect, CornerRadius::same(18), pal.input);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(18),
        Stroke::new(1.0, pal.border),
        egui::epaint::StrokeKind::Middle,
    );
    let mut x = rect.left() + gap;
    let mut clicked = None;
    for (i, (value, label)) in options.iter().enumerate() {
        let seg_rect = egui::Rect::from_min_size(egui::pos2(x, rect.top() + 4.0), segment_sizes[i]);
        let resp = ui.allocate_rect(seg_rect, Sense::click());
        let selected = *current == *value;
        if selected {
            ui.painter()
                .rect_filled(seg_rect, CornerRadius::same(14), pal.accent);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(seg_rect, CornerRadius::same(14), pal.button);
        }
        let text_color = if selected {
            pal.on_accent
        } else if resp.hovered() {
            pal.text
        } else {
            pal.text_secondary
        };
        let galley = ui.painter().layout_no_wrap(
            label.clone(),
            FontId::new(text_size, FontFamily::Proportional),
            text_color,
        );
        let pos = egui::pos2(
            seg_rect.center().x - galley.size().x / 2.0,
            seg_rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(pos, galley, pal.text_secondary);
        if resp.clicked() {
            clicked = Some(*value);
        }
        x = seg_rect.right() + gap;
    }
    if let Some(value) = clicked {
        *current = value;
    }
}

fn icon_family(icon: &str) -> FontFamily {
    let code = icon.chars().next().map(|c| c as u32);
    match code {
        Some(n) if (0xE000..=0xF8FF).contains(&n) => FontFamily::Name("MDL2".into()),
        _ => FontFamily::Proportional,
    }
}

fn icon_text(icon: &str) -> &str {
    if icon.is_empty() {
        "·"
    } else {
        icon
    }
}

fn language_label(code: &str) -> &'static str {
    match code {
        "en" => "English",
        "de" => "Deutsch",
        "fr" => "Français",
        "es" => "Español",
        "it" => "Italiano",
        "pt" => "Português",
        "ru" => "Русский",
        "ja" => "日本語",
        "ko" => "한국어",
        "zh" => "中文",
        _ => "English",
    }
}

fn vk_label(vk: u32) -> &'static str {
    if vk == 0 {
        return "None";
    }
    match vk {
        0x0D => "Enter",
        0x1B => "Esc",
        0x20 => "Space",
        0x09 => "Tab",
        0x41 => "A",
        0x42 => "B",
        0x43 => "C",
        0x44 => "D",
        0x45 => "E",
        0x46 => "F",
        0x47 => "G",
        0x48 => "H",
        0x49 => "I",
        0x4A => "J",
        0x4B => "K",
        0x4C => "L",
        0x4D => "M",
        0x4E => "N",
        0x4F => "O",
        0x50 => "P",
        0x51 => "Q",
        0x52 => "R",
        0x53 => "S",
        0x54 => "T",
        0x55 => "U",
        0x56 => "V",
        0x57 => "W",
        0x58 => "X",
        0x59 => "Y",
        0x5A => "Z",
        _ => "Key",
    }
}

fn key_to_vk(key: Key) -> u32 {
    match key {
        Key::A => 0x41,
        Key::B => 0x42,
        Key::C => 0x43,
        Key::D => 0x44,
        Key::E => 0x45,
        Key::F => 0x46,
        Key::G => 0x47,
        Key::H => 0x48,
        Key::I => 0x49,
        Key::J => 0x4A,
        Key::K => 0x4B,
        Key::L => 0x4C,
        Key::M => 0x4D,
        Key::N => 0x4E,
        Key::O => 0x4F,
        Key::P => 0x50,
        Key::Q => 0x51,
        Key::R => 0x52,
        Key::S => 0x53,
        Key::T => 0x54,
        Key::U => 0x55,
        Key::V => 0x56,
        Key::W => 0x57,
        Key::X => 0x58,
        Key::Y => 0x59,
        Key::Z => 0x5A,
        Key::Enter => 0x0D,
        Key::Escape => 0x1B,
        Key::Space => 0x20,
        Key::Tab => 0x09,
        _ => 0,
    }
}

fn icon_button(
    ui: &mut egui::Ui,
    enabled: bool,
    glyph: &str,
    fill: Color32,
    text_color: Color32,
    border: Option<Color32>,
) -> egui::Response {
    let mut resp = None;
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, r) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::click());
        ui.painter().rect_filled(rect, CornerRadius::same(14), fill);
        if let Some(c) = border {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(14),
                Stroke::new(1.0, c),
                egui::epaint::StrokeKind::Middle,
            );
        }
        let galley = ui
            .painter()
            .layout_no_wrap(glyph.to_string(), FontId::new(14.0, FontFamily::Name("MDL2".into())), text_color);
        let gs = galley.size();
        let pos = egui::pos2(rect.center().x - gs.x / 2.0, rect.center().y - gs.y / 2.0);
        ui.painter().galley(pos, galley, text_color);
        resp = Some(r);
    });
    resp.unwrap()
}

fn draw_action_row(
    ui: &mut egui::Ui,
    pal: &themes::Palette,
    app: &mut SettingsApp,
    index: usize,
    t: &dyn Fn(&str) -> String,
    move_up: &mut Option<usize>,
    move_down: &mut Option<usize>,
    remove: &mut Option<usize>,
) {
    let action = &app.settings.actions[index];
    let icon = action.icon.clone();
    let result = action.result_action.clone();
    let clean = action.clean_output;
    let requires = action.is_selection_required();
    let count = app.settings.actions.len();
    let mut contents = |ui: &mut egui::Ui| {
        ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
            let icon_glyph = icon_text(&icon);
            let icon_galley = ui.painter().layout_no_wrap(
                icon_glyph.to_string(),
                FontId::new(18.0, icon_family(icon_glyph)),
                pal.accent_text,
            );
            let icon_size = icon_galley.size();
            let (_, icon_rect) = ui.allocate_space(egui::vec2(32.0, 32.0));
            ui.painter()
                .rect_filled(icon_rect, CornerRadius::same(6), pal.button);
            ui.painter().rect_stroke(
                icon_rect,
                CornerRadius::same(6),
                Stroke::new(1.0, pal.border),
                egui::epaint::StrokeKind::Middle,
            );
            let icon_pos = egui::pos2(
                icon_rect.center().x - icon_size.x / 2.0,
                icon_rect.center().y - icon_size.y / 2.0,
            );
            ui.painter()
                .galley(icon_pos, icon_galley.clone(), pal.text_secondary);
            ui.add_space(8.0);
            let name_input = &mut app.settings.actions[index].name;
            TextEdit::singleline(name_input)
                .font(FontId::new(13.0, FontFamily::Proportional))
                .desired_width(120.0)
                .ui(ui);
            ui.add_space(4.0);
            egui::ComboBox::from_id_salt(format!("action-{index}-result"))
                .width(120.0)
                .selected_text(result.clone())
                .show_ui(ui, |ui| {
                    let a = &mut app.settings.actions[index];
                    for (value, key) in [
                        ("Replace", "Str_ActionReplace"),
                        ("Copy", "Str_ActionCopy"),
                        ("Popup", "Str_ActionPopup"),
                    ] {
                        ui.selectable_value(&mut a.result_action, value.to_string(), t(key));
                    }
                });
            ui.add_space(4.0);
            let mut sel = requires;
            mini_toggle(pal, ui, &mut sel, &t("Str_RequiresSelection"));
            ui.label(RichText::new(t("Str_RequiresSelectionLabel")).size(11.0).color(pal.text_secondary));
            let a = &mut app.settings.actions[index];
            a.requires_selection = Some(sel);
            ui.add_space(4.0);
            if icon_button(
                ui,
                index > 0,
                "\u{E70E}",
                pal.button,
                pal.text,
                Some(pal.border),
            )
            .clicked()
            {
                *move_up = Some(index);
            }
            if icon_button(
                ui,
                index + 1 < count,
                "\u{E70D}",
                pal.button,
                pal.text,
                Some(pal.border),
            )
            .clicked()
            {
                *move_down = Some(index);
            }
            let delete_clicked = icon_button(
                ui,
                true,
                "\u{E74D}",
                pal.error_container,
                pal.on_error_container,
                None,
            )
            .clicked();
            if delete_clicked {
                *remove = Some(index);
            }
        });
        ui.add_space(6.0);
        ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
            ui.add_space(44.0);
            let mut cl = clean;
            mini_toggle(pal, ui, &mut cl, &t("Str_CleanOutputTooltip"));
            app.settings.actions[index].clean_output = cl;
            ui.label(RichText::new(t("Str_ResultOnly")).size(11.0).color(pal.text_secondary));
        });
        ui.add_space(6.0);
        ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
            ui.add_space(44.0);
            ui.label(
                RichText::new(t("Str_Prompt"))
                    .size(11.0)
                    .color(pal.text_secondary),
            );
            ui.add_space(4.0);
            TextEdit::singleline(&mut app.settings.actions[index].prompt_format)
                .font(FontId::new(11.0, FontFamily::Monospace))
                .desired_width(f32::INFINITY)
                .ui(ui)
                .on_hover_text(t("Str_PromptHint"));
        });
    };
    ui.add_space(6.0);
    egui::Frame::group(ui.style())
        .fill(pal.action_row)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(10, 10))
        .outer_margin(egui::Margin::symmetric(0, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_rect_before_wrap().width());
            contents(ui);
        });
}

impl eframe::App for SettingsApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let c = self.pal.window_bg;
        [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0]
    }

    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();
        if self.capturing_hotkey {
            let (mods, pressed) = root_ui.input(|input| {
                let mut modifiers = 0u32;
                if input.modifiers.ctrl {
                    modifiers |= 0x02;
                }
                if input.modifiers.alt {
                    modifiers |= 0x01;
                }
                if input.modifiers.shift {
                    modifiers |= 0x04;
                }
                let key = input.keys_down.iter().next().copied().or_else(|| {
                    input.events.iter().find_map(|event| match event {
                        egui::Event::Key {
                            key, pressed: true, ..
                        } => Some(*key),
                        _ => None,
                    })
                });
                (modifiers, key)
            });
            if let Some(key) = pressed {
                if key == Key::Escape {
                    self.capturing_hotkey = false;
                } else {
                    let vk = key_to_vk(key);
                    if vk != 0 {
                        self.settings.hotkey_modifiers = mods;
                        self.settings.hotkey_virtual_key = vk;
                        self.capturing_hotkey = false;
                    }
                }
            }
        }
        if self.status_kind == StatusKind::Success {
            if let Some(started) = self.status_time {
                if started.elapsed() > std::time::Duration::from_secs(4) {
                    self.set_status(StatusKind::None, String::new());
                }
            }
        }
        if self.settings.theme != self.applied_theme {
            self.applied_theme = self.settings.theme;
            self.pal = themes::Palette::for_theme(self.settings.theme);
            ctx.set_visuals(build_visuals(self.settings.theme));
        }
        let rect = root_ui.available_rect_before_wrap();
        let w = rect.width();
        let title_rect = egui::Rect::from_min_size(rect.min, egui::vec2(w, HEADER_H));
        let footer_rect = egui::Rect::from_min_size(
            rect.min + egui::vec2(0.0, rect.height() - FOOTER_H),
            egui::vec2(w, FOOTER_H),
        );
        let middle_h = rect.height() - HEADER_H - FOOTER_H;
        let sidebar_rect = egui::Rect::from_min_size(
            rect.min + egui::vec2(CONTENT_PAD, HEADER_H),
            egui::vec2(SIDEBAR_W, middle_h),
        );
        let content_rect = egui::Rect::from_min_max(
            egui::pos2(CONTENT_PAD + SIDEBAR_W + SIDE_GAP, HEADER_H),
            rect.max - egui::vec2(0.0, FOOTER_H),
        );
        root_ui.painter().rect_filled(title_rect, 0.0, self.pal.bar);
        root_ui.painter().line_segment(
            [title_rect.left_bottom(), title_rect.right_bottom()],
            Stroke::new(1.0, self.pal.border),
        );
        let mut title_ui = root_ui.new_child(
            UiBuilder::new()
                .max_rect(egui::Rect::from_min_max(
                    title_rect.min + egui::vec2(CONTENT_PAD, 0.0),
                    title_rect.max - egui::vec2(CONTENT_PAD, 0.0),
                ))
                .layout(Layout::top_down(Align::Center)),
        );
        self.draw_title_row(&mut title_ui, &ctx);
        let mut sidebar_ui = root_ui.new_child(
            UiBuilder::new()
                .max_rect(sidebar_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        self.draw_sidebar(&mut sidebar_ui);
        let active = self.active_section;
        let mut content_ui = root_ui.new_child(UiBuilder::new().max_rect(content_rect));
        egui::ScrollArea::vertical()
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .id_salt(format!("settings_scroll_{}", active))
            .content_margin(egui::Margin {
                left: 0,
                right: CONTENT_PAD as i8,
                top: 0,
                bottom: 0,
            })
            .show(&mut content_ui, |ui| {
                match active {
                    0 => self.draw_api(ui),
                    1 => self.draw_appearance(ui),
                    2 => self.draw_behavior(ui),
                    3 => self.draw_popup(ui),
                    4 => self.draw_quick_actions(ui),
                    5 => self.draw_ai_actions(ui),
                    _ => self.draw_action_pack(ui),
                }
                ui.add_space(10.0);
            });
        root_ui
            .painter()
            .rect_filled(footer_rect, 0.0, self.pal.bar);
        root_ui.painter().line_segment(
            [footer_rect.left_top(), footer_rect.right_top()],
            Stroke::new(1.0, self.pal.border),
        );
        let footer_content_rect = egui::Rect::from_min_size(
            footer_rect.min + egui::vec2(CONTENT_PAD, 0.0),
            egui::vec2(w - CONTENT_PAD * 2.0, FOOTER_H),
        );
        let mut footer_ui = root_ui.new_child(
            UiBuilder::new()
                .max_rect(footer_content_rect)
                .layout(Layout::top_down(Align::Center)),
        );
        self.draw_footer(&mut footer_ui, &ctx);
    }
}
