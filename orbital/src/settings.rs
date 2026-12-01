use egui::{
    Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Key, Layout, RichText,
    Response, Sense, UiBuilder, ViewportBuilder, Widget,
};

use crate::config::{self, ActionProfile, AppSettings, ButtonDisplayMode, Theme};
use crate::{i18n, themes};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const ACCENT: Color32 = Color32::from_rgb(0xC4, 0xB5, 0xFD);
const ACCENT_TEXT: Color32 = Color32::from_rgb(0x21, 0x1A, 0x2E);

#[derive(Clone, Copy, PartialEq)]
enum StatusKind {
    None,
    Success,
    Error,
}

fn build_visuals(theme: Theme) -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();
    themes::apply(&mut visuals, theme, themes::system_accent());
    themes::polish(&mut visuals);
    visuals
}

pub fn run() -> i32 {
    let (settings, _) = config::load();
    let mut app = SettingsApp::new(settings);
    let options = eframe::NativeOptions {
        centered: true,
        viewport: ViewportBuilder::default()
            .with_title("Orbital Settings")
            .with_inner_size((700.0, 860.0))
            .with_min_inner_size(egui::vec2(560.0, 620.0)),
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
    dark: bool,
    pal: themes::Palette,
}

impl SettingsApp {
    fn new(settings: AppSettings) -> Self {
        let key_configured = !settings.encrypted_api_key.is_empty();
        let pal = themes::Palette::for_theme(settings.theme);
        let dark = pal.dark;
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
            dark,
            pal,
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
        self.set_status(StatusKind::Success, "Saved".into());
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

    fn card_fill(&self) -> Color32 {
        self.pal.surface
    }

    fn faint_fill(&self) -> Color32 {
        self.pal.elevated
    }

    fn separator_color(&self) -> Color32 {
        self.pal.border
    }

    fn card_border(&self) -> Color32 {
        self.pal.border
    }

    fn section_title_color(&self) -> Color32 {
        self.pal.accent_text
    }

    fn delete_color(&self) -> Color32 {
        self.pal.danger
    }

    fn status_color(&self) -> Color32 {
        match self.status_kind {
            StatusKind::Success => self.pal.success,
            StatusKind::Error => self.delete_color(),
            StatusKind::None => Color32::TRANSPARENT,
        }
    }

    fn draw_title_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let locale = self.settings.language.clone();
        let exit_label = i18n::text(&locale, "Str_TrayExit");
        let github_label = i18n::text(&locale, "Str_GitHubLink");
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let (_, dot_rect) = ui.allocate_space(egui::vec2(12.0, 12.0));
            ui.painter().circle_filled(dot_rect.center(), 4.5, ACCENT);
            ui.label(RichText::new("Orbital").size(19.0).strong());
            ui.label(RichText::new(format!("v{VERSION}")).size(12.0).weak());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(RichText::new(exit_label).size(12.0).weak()).clicked() {
                    *self.exit_code.lock().unwrap() = 42;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                ui.hyperlink_to(RichText::new(github_label).size(12.0), "https://github.com/CrowKing63/Orbital");
            });
        });
    }

    fn draw_footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let locale = self.settings.language.clone();
        let save_label = i18n::text(&locale, "Str_Save");
        let cancel_label = i18n::text(&locale, "Str_Cancel");
        ui.add_space(6.0);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if !self.status.is_empty() {
                ui.label(
                    RichText::new(self.status.clone())
                        .size(12.0)
                        .color(self.status_color()),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new(save_label).strong().color(ACCENT_TEXT).size(13.0))
                            .fill(ACCENT)
                            .min_size(egui::vec2(92.0, 32.0)),
                    )
                    .clicked()
                {
                    self.save();
                }
                if ui
                    .button(RichText::new(cancel_label).size(13.0).weak())
                    .clicked()
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }

    fn draw_api(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        section(ui, t("Str_ApiSettings"), self.card_fill(), self.card_border(), self.section_title_color(), |ui| {
            form_row(ui, t("Str_ApiBaseUrl"), |ui| {
                egui::TextEdit::singleline(&mut self.settings.api_base_url)
                    .desired_width(f32::INFINITY)
                    .ui(ui);
            });
            form_row(ui, t("Str_Model"), |ui| {
                egui::TextEdit::singleline(&mut self.settings.model_name)
                    .desired_width(f32::INFINITY)
                    .ui(ui);
            });
            form_row(ui, t("Str_ApiKey"), |ui| {
                egui::TextEdit::singleline(&mut self.api_key_input)
                    .password(true)
                    .desired_width(f32::INFINITY)
                    .ui(ui);
                if self.key_configured {
                    ui.label(RichText::new("\u{E73E} set").size(12.0).color(self.pal.success));
                }
            });
        });
    }

    fn draw_appearance(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        section(ui, t("Str_Appearance"), self.card_fill(), self.card_border(), self.section_title_color(), |ui| {
            form_row(ui, t("Str_Theme"), |ui| {
                ui.horizontal(|ui| {
                    let options = [
                        (Theme::Dark, "Str_ThemeDark"),
                        (Theme::Light, "Str_ThemeLight"),
                        (Theme::System, "Str_ThemeSystem"),
                    ];
                    for (value, key) in options {
                        let selected = self.settings.theme == value;
                        let label = RichText::new(t(key)).size(12.0);
                        let label = if selected {
                            label.strong().color(ACCENT_TEXT)
                        } else {
                            label.weak()
                        };
                        let button = egui::Button::new(label).corner_radius(CornerRadius::same(8));
                        let button = if selected {
                            button.fill(ACCENT)
                        } else {
                            button.fill(Color32::TRANSPARENT)
                        };
                        if ui.add(button).clicked() {
                            self.settings.theme = value;
                        }
                    }
                });
            });
            form_row(ui, t("Str_Language"), |ui| {
                egui::ComboBox::from_id_salt("language")
                    .width(220.0)
                    .selected_text(language_label(&self.settings.language))
                    .show_ui(ui, |ui| {
                        for code in ["en", "ko", "ja", "zh", "es", "fr", "de", "pt", "ru", "it"] {
                            ui.selectable_value(
                                &mut self.settings.language,
                                code.to_string(),
                                language_label(code),
                            );
                        }
                    });
            });
        });
    }

    fn draw_behavior(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        section(ui, t("Str_General"), self.card_fill(), self.card_border(), self.section_title_color(), |ui| {
            form_row(ui, t("Str_RunAtStartup"), |ui| {
                toggle(&self.pal, ui, &mut self.settings.run_at_startup, t("Str_RunAtStartup").to_string());
            });
            form_row(ui, t("Str_EnableSoundEffects"), |ui| {
                toggle(&self.pal, ui, &mut self.settings.sound_enabled, t("Str_EnableSoundEffects").to_string());
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(t("Str_PopupTriggers"))
                    .size(10.0)
                    .strong()
                    .color(self.section_title_color())
                    .extra_letter_spacing(0.8),
            );
            ui.add_space(4.0);
            form_row(ui, t("Str_TriggerDrag"), |ui| {
                toggle(&self.pal, ui, &mut self.settings.enable_drag_trigger, t("Str_TriggerDrag").to_string());
            });
            form_row(ui, t("Str_TriggerDoubleClick"), |ui| {
                toggle(&self.pal, ui, &mut self.settings.enable_double_click_trigger, t("Str_TriggerDoubleClick").to_string());
            });
            form_row(ui, t("Str_TriggerLongPress"), |ui| {
                toggle(&self.pal, ui, &mut self.settings.enable_long_press_trigger, t("Str_TriggerLongPress").to_string());
            });
            form_row(ui, t("Str_TriggerKeyboard"), |ui| {
                toggle(&self.pal, ui, &mut self.settings.enable_keyboard_selection_trigger, t("Str_TriggerKeyboard").to_string());
            });
            ui.add_space(6.0);
            form_row(ui, t("Str_KeyboardShortcut"), |ui| {
                let hotkey_text = if self.capturing_hotkey {
                    "Press a key…".to_string()
                } else {
                    self.hotkey_label()
                };
                let button = if self.capturing_hotkey {
                    egui::Button::new(RichText::new(hotkey_text).strong().color(ACCENT_TEXT)).fill(ACCENT)
                } else {
                    egui::Button::new(RichText::new(hotkey_text).weak())
                };
                if ui.add(button).clicked() {
                    self.capturing_hotkey = true;
                }
                if ui.button(RichText::new(t("Str_Clear")).weak()).clicked() {
                    self.settings.hotkey_modifiers = 0;
                    self.settings.hotkey_virtual_key = 0;
                    self.capturing_hotkey = false;
                }
            });
        });
    }

    fn draw_popup(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        section(ui, t("Str_ResultPopup"), self.card_fill(), self.card_border(), self.section_title_color(), |ui| {
            form_row(ui, t("Str_PopupPosition"), |ui| {
                let current = match self.settings.popup_placement {
                    config::PopupPlacementMode::BottomRight => t("Str_PopupPositionBottomRight"),
                    config::PopupPlacementMode::NearCursor => t("Str_PopupPositionNearCursor"),
                    config::PopupPlacementMode::NearSelection => {
                        t("Str_PopupPositionNearSelection")
                    }
                    config::PopupPlacementMode::NearActionBar => {
                        t("Str_PopupPositionNearActionBar")
                    }
                };
                egui::ComboBox::from_id_salt("popup_position")
                    .width(f32::INFINITY)
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.settings.popup_placement,
                            config::PopupPlacementMode::BottomRight,
                            t("Str_PopupPositionBottomRight"),
                        );
                        ui.selectable_value(
                            &mut self.settings.popup_placement,
                            config::PopupPlacementMode::NearCursor,
                            t("Str_PopupPositionNearCursor"),
                        );
                        ui.selectable_value(
                            &mut self.settings.popup_placement,
                            config::PopupPlacementMode::NearSelection,
                            t("Str_PopupPositionNearSelection"),
                        );
                        ui.selectable_value(
                            &mut self.settings.popup_placement,
                            config::PopupPlacementMode::NearActionBar,
                            t("Str_PopupPositionNearActionBar"),
                        );
                    });
            });
            form_row(ui, t("Str_PopupAutoClose"), |ui| {
                toggle(&self.pal, ui, &mut self.settings.popup_auto_close_enabled, t("Str_PopupAutoClose").to_string());
            });
            form_row(ui, t("Str_PopupAutoCloseSeconds"), |ui| {
                let enabled = self.settings.popup_auto_close_enabled;
                ui.add_enabled(
                    enabled,
                    egui::Slider::new(&mut self.settings.popup_auto_close_seconds, 1..=120),
                );
            });
        });
    }

    fn draw_actions(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let t = |key: &str| i18n::text(&locale, key);
        section(ui, t("Str_Actions"), self.card_fill(), self.card_border(), self.section_title_color(), |ui| {
            ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
                egui::TextEdit::singleline(&mut self.new_action_name)
                    .desired_width(220.0)
                    .ui(ui);
                if ui.add(egui::Button::new(RichText::new(t("Str_AddAction")).strong().color(ACCENT_TEXT)).fill(ACCENT)).clicked() {
                    let name = self.new_action_name.trim();
                    if name.is_empty() {
                        self.set_status(StatusKind::Error, t("Str_ButtonNameRequired"));
                    } else if self
                        .settings
                        .actions
                        .iter()
                        .any(|a| a.name.eq_ignore_ascii_case(name))
                    {
                        self.set_status(StatusKind::Error, "Duplicate action name.".into());
                    } else {
                        self.settings.actions.push(ActionProfile {
                            name: name.to_string(),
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
            ui.add_space(8.0);

            let mut move_up: Option<usize> = None;
            let mut move_down: Option<usize> = None;
            let mut remove: Option<usize> = None;
            for index in 0..self.settings.actions.len() {
                egui::Frame::new()
                    .fill(self.faint_fill())
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.take_available_width();
                        ui.horizontal(|ui| {
                            let action = &mut self.settings.actions[index];
                            let icon = action.icon.clone();
                            ui.scope(|ui| {
                                ui.set_width(24.0);
                                ui.label(
                                    RichText::new(icon_preview(&icon))
                                        .size(13.0)
                                        .family(icon_family(&icon)),
                                );
                            });
                            egui::TextEdit::singleline(&mut action.name)
                                .desired_width(130.0)
                                .ui(ui);
                            egui::ComboBox::from_id_salt(format!("action-{index}"))
                                .selected_text(action.result_action.clone())
                                .show_ui(ui, |ui| {
                                    for (value, key) in [
                                        ("Replace", "Str_ActionReplace"),
                                        ("Copy", "Str_ActionCopy"),
                                        ("Popup", "Str_ActionPopup"),
                                        ("Browser", "Str_ActionBrowser"),
                                        ("DirectCopy", "Str_ActionDirectCopy"),
                                        ("Cut", "Str_ActionCut"),
                                        ("Paste", "Str_ActionPaste"),
                                        ("SimulateKey", "Str_ActionSimulateKey"),
                                        ("SelectAll", "Str_ActionSelectAll"),
                                    ] {
                                        ui.selectable_value(
                                            &mut action.result_action,
                                            value.to_string(),
                                            t(key),
                                        );
                                    }
                                });
                            let mut selected = action.is_selection_required();
                            toggle(&self.pal, ui, &mut selected, t("Str_RequiresSelection").to_string());
                            action.requires_selection = Some(selected);
                            toggle(&self.pal, ui, &mut action.clean_output, t("Str_CleanOutputTooltip").to_string());
                            if ui.add_enabled(
                                index > 0,
                                egui::Button::new(mdl2("\u{E70E}")).fill(Color32::TRANSPARENT),
                            )
                            .clicked()
                            {
                                move_up = Some(index);
                            }
                            if ui.add_enabled(
                                index + 1 < self.settings.actions.len(),
                                egui::Button::new(mdl2("\u{E70D}")).fill(Color32::TRANSPARENT),
                            )
                            .clicked()
                            {
                                move_down = Some(index);
                            }
                            if ui.add(
                                egui::Button::new(mdl2("\u{E74D}").color(self.delete_color()))
                                    .fill(Color32::TRANSPARENT),
                            )
                            .clicked()
                            {
                                remove = Some(index);
                            }
                        });
                        ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
                            ui.add_space(28.0);
                            ui.label(RichText::new(t("Str_Prompt")).weak());
                            egui::TextEdit::singleline(&mut self.settings.actions[index].prompt_format)
                                .desired_width(f32::INFINITY)
                                .ui(ui)
                                .on_hover_text(t("Str_PromptHint"));
                        });
                    });
                ui.add_space(4.0);
            }
            if let Some(i) = move_up {
                if i > 0 {
                    self.settings.actions.swap(i, i - 1);
                }
            }
            if let Some(i) = move_down {
                if i + 1 < self.settings.actions.len() {
                    self.settings.actions.swap(i, i + 1);
                }
            }
            if let Some(i) = remove {
                self.settings.actions.remove(i);
            }

            ui.add_space(8.0);
            ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
                egui::TextEdit::singleline(&mut self.pack_path)
                    .desired_width(320.0)
                    .ui(ui);
                if ui.button(RichText::new(t("Str_Export")).weak()).clicked() {
                    match std::fs::write(&self.pack_path, config::export_actions(&self.settings)) {
                        Ok(()) => self.set_status(StatusKind::Success, "Actions exported".into()),
                        Err(e) => self.set_status(StatusKind::Error, format!("Export failed: {e}")),
                    }
                }
                if ui.button(RichText::new(format!("{} (merge)", t("Str_Import"))).weak()).clicked() {
                    self.import_pack(false);
                }
                if ui.button(RichText::new(format!("{} (replace)", t("Str_Import"))).weak())
                    .clicked()
                {
                    self.import_pack(true);
                }
            });
        });
    }

    fn import_pack(&mut self, replace: bool) {
        match std::fs::read_to_string(&self.pack_path) {
            Ok(json) => match config::import_actions(&json, replace, &mut self.settings) {
                Ok(()) => self.set_status(StatusKind::Success, "Actions imported".into()),
                Err(e) => self.set_status(StatusKind::Error, e),
            },
            Err(e) => self.set_status(StatusKind::Error, format!("Import failed: {e}")),
        }
    }
}

fn section(
    ui: &mut egui::Ui,
    title: String,
    fill: Color32,
    border: Color32,
    title_color: Color32,
    mut add: impl FnMut(&mut egui::Ui),
) {
    ui.add_space(8.0);
    let outer_rect = ui.available_rect_before_wrap();
    let inner_margin = 20.0;

    let content_height = {
        let mut sizing_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(outer_rect.shrink(inner_margin))
                .sizing_pass()
                .invisible(),
        );
        card_heading(&mut sizing_ui, &title, title_color);
        add(&mut sizing_ui);
        sizing_ui.min_size().y + 2.0
    };

    let card_height = content_height + inner_margin * 2.0;
    let card_rect = egui::Rect::from_min_size(outer_rect.min, egui::vec2(outer_rect.width(), card_height));

    ui.allocate_rect(card_rect, Sense::hover());
    ui.painter().rect_filled(card_rect, 14.0, fill);
    ui.painter()
        .rect_stroke(
            card_rect,
            14.0,
            egui::Stroke::new(1.0, border),
            egui::epaint::StrokeKind::Middle,
        );

    let content_rect = card_rect.shrink(inner_margin);
    let mut content_ui = ui.new_child(UiBuilder::new().max_rect(content_rect));
    card_heading(&mut content_ui, &title, title_color);
    add(&mut content_ui);
}

fn card_heading(ui: &mut egui::Ui, title: &str, title_color: Color32) {
    ui.label(
        RichText::new(title.to_string())
            .size(11.0)
            .strong()
            .color(title_color)
            .extra_letter_spacing(1.1),
    );
    ui.add_space(10.0);
}

fn form_row(ui: &mut egui::Ui, text: String, add: impl FnOnce(&mut egui::Ui)) {
    ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
        ui.scope(|ui| {
            ui.set_width(150.0);
            egui::Label::new(RichText::new(text).weak()).wrap().ui(ui);
        });
        add(ui);
    });
}

fn toggle(pal: &themes::Palette, ui: &mut egui::Ui, value: &mut bool, tooltip: String) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(34.0, 20.0), Sense::click());
    let on = *value;
    let hovered = resp.hovered();
    let fill = if on {
        ACCENT
    } else if hovered {
        if pal.dark {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x26)
        } else {
            Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x1F)
        }
    } else if pal.dark {
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x14)
    } else {
        Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x14)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    let knob_x = if on { rect.right() - 10.0 } else { rect.left() + 10.0 };
    let center = egui::Pos2::new(knob_x, rect.center().y);
    ui.painter().circle_filled(center, 8.0, Color32::WHITE);
    if !on {
        ui.painter().circle_stroke(center, 7.5, egui::Stroke::new(1.0, pal.border));
    }
    resp.on_hover_text(tooltip)
}

fn mdl2(glyph: &str) -> RichText {
    RichText::new(glyph).size(11.0).family(FontFamily::Name("MDL2".into()))
}

fn icon_preview(icon: &str) -> &str {
    if icon.is_empty() {
        "·"
    } else {
        icon
    }
}

fn icon_family(icon: &str) -> FontFamily {
    let code = icon.chars().next().map(|c| c as u32);
    match code {
        Some(n) if (0xE000..=0xF8FF).contains(&n) => FontFamily::Name("MDL2".into()),
        _ => FontFamily::Proportional,
    }
}

fn language_label(code: &str) -> &'static str {
    match code {
        "en" => "English",
        "ko" => "한국어",
        "ja" => "日本語",
        "zh" => "中文",
        "es" => "Español",
        "fr" => "Français",
        "de" => "Deutsch",
        "pt" => "Português",
        "ru" => "Русский",
        "it" => "Italiano",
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

impl eframe::App for SettingsApp {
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
                        egui::Event::Key { key, pressed: true, .. } => Some(*key),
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
            self.dark = self.pal.dark;
            ctx.set_visuals(build_visuals(self.settings.theme));
        }

        let rect = root_ui.available_rect_before_wrap();
        let title_h = 54.0;
        let footer_h = 72.0;
        let w = rect.width();
        let title_rect = egui::Rect::from_min_size(rect.min, egui::vec2(w, title_h));
        let footer_rect = egui::Rect::from_min_size(
            rect.min + egui::vec2(0.0, rect.height() - footer_h),
            egui::vec2(w, footer_h),
        );
        let content_rect = egui::Rect::from_min_size(
            rect.min + egui::vec2(18.0, title_h),
            egui::vec2(w - 36.0, rect.height() - title_h - footer_h),
        );

        let mut title_ui = root_ui.new_child(
            UiBuilder::new()
                .max_rect(title_rect)
                .layout(Layout::top_down(Align::Center)),
        );
        self.draw_title_row(&mut title_ui, &ctx);
        title_ui.painter().line_segment(
            [title_rect.left_bottom(), title_rect.right_bottom()],
            egui::Stroke::new(1.0, self.separator_color()),
        );

        let mut content_ui = root_ui.new_child(UiBuilder::new().max_rect(content_rect));
        egui::ScrollArea::vertical()
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .id_salt("settings_scroll")
            .show(&mut content_ui, |ui| {
            self.draw_api(ui);
            self.draw_appearance(ui);
            self.draw_behavior(ui);
            self.draw_popup(ui);
            self.draw_actions(ui);
            ui.add_space(8.0);
        });

        root_ui.painter().rect_filled(footer_rect, 0.0, self.pal.surface);
        root_ui.painter().line_segment(
            [footer_rect.left_top(), footer_rect.right_top()],
            egui::Stroke::new(1.0, self.separator_color()),
        );
        let footer_content_rect = egui::Rect::from_min_size(
            footer_rect.min + egui::vec2(18.0, 0.0),
            egui::vec2(w - 36.0, footer_h),
        );
        let mut footer_ui = root_ui.new_child(
            UiBuilder::new()
                .max_rect(footer_content_rect)
                .layout(Layout::top_down(Align::Center)),
        );
        self.draw_footer(&mut footer_ui, &ctx);
    }
}
