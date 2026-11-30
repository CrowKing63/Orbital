use egui::{Key, ViewportBuilder};
use serde::{Deserialize, Serialize};

use crate::config::{self, ActionProfile, AppSettings, ButtonDisplayMode, Theme};
use crate::{i18n, themes};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsResult {
    pub saved: bool,
    pub quit_app: bool,
}

pub fn run() -> i32 {
    let (settings, _) = config::load();
    let mut app = SettingsApp::new(settings);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Orbital Settings")
            .with_inner_size((620.0, 780.0)),
        ..Default::default()
    };
    let exit_code = std::sync::Arc::new(std::sync::Mutex::new(0i32));
    let captured = exit_code.clone();
    let _ = eframe::run_native(
        "Orbital",
        options,
        Box::new(move |cc: &eframe::CreationContext<'_>| {
            let mut visuals = egui::Visuals::dark();
            themes::apply(&mut visuals, app.settings.theme, themes::system_accent());
            cc.egui_ctx.set_visuals(visuals);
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
    pack_path: String,
    new_action_name: String,
    exit_code: std::sync::Arc<std::sync::Mutex<i32>>,
}

impl SettingsApp {
    fn new(settings: AppSettings) -> Self {
        let key_configured = !settings.encrypted_api_key.is_empty();
        Self {
            settings,
            api_key_input: String::new(),
            key_configured,
            capturing_hotkey: false,
            status: String::new(),
            pack_path: String::new(),
            new_action_name: String::new(),
            exit_code: std::sync::Arc::new(std::sync::Mutex::new(0)),
        }
    }

    fn save(&mut self) {
        if !self.api_key_input.is_empty() {
            match crate::dpapi::protect(&self.api_key_input) {
                Ok(encoded) => self.settings.encrypted_api_key = encoded,
                Err(e) => {
                    self.status = format!("API key encryption failed: {e}");
                    return;
                }
            }
        }
        config::normalize(&mut self.settings);
        if let Err(e) = config::save(&self.settings) {
            self.status = format!("Save failed: {e}");
            return;
        }
        if let Err(e) = config::apply_startup(self.settings.run_at_startup) {
            self.status = format!("Settings saved; startup toggle failed: {e}");
            return;
        }
        self.status = "Saved".into();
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

    fn draw_general(&mut self, ui: &mut egui::Ui) {
        let locale = self.settings.language.clone();
        let label = |key: &str| i18n::text(&locale, key);
        ui.heading(label("Str_General"));
        ui.horizontal(|ui| {
            ui.label(label("Str_ApiBaseUrl"));
            ui.text_edit_singleline(&mut self.settings.api_base_url);
        });
        ui.horizontal(|ui| {
            ui.label(label("Str_Model"));
            ui.text_edit_singleline(&mut self.settings.model_name);
        });
        ui.horizontal(|ui| {
            ui.label(format!("{}: {}", label("Str_ApiKey"), if self.key_configured { "set" } else { "-" }));
            ui.text_edit_singleline(&mut self.api_key_input);
        });
        ui.horizontal(|ui| {
            ui.label("Theme");
            egui::ComboBox::from_label("")
                .selected_text(format!("{:?}", self.settings.theme))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.settings.theme, Theme::Dark, "Dark");
                    ui.selectable_value(&mut self.settings.theme, Theme::Light, "Light");
                    ui.selectable_value(&mut self.settings.theme, Theme::System, "System");
                });
        });
        ui.horizontal(|ui| {
            ui.label("Language");
            egui::ComboBox::from_label(" ")
                .selected_text(self.settings.language.clone())
                .show_ui(ui, |ui| {
                    for locale in ["en", "ko", "ja", "zh", "es", "fr", "de", "pt", "ru", "it"] {
                        ui.selectable_value(&mut self.settings.language, locale.to_string(), locale);
                    }
                });
        });
        ui.checkbox(&mut self.settings.run_at_startup, "Run at startup");
        ui.checkbox(&mut self.settings.sound_enabled, "Sound");
        ui.separator();
        ui.heading("Triggers");
        ui.checkbox(&mut self.settings.enable_drag_trigger, "Drag end");
        ui.checkbox(&mut self.settings.enable_double_click_trigger, "Double / triple click");
        ui.checkbox(&mut self.settings.enable_long_press_trigger, "Long press");
        ui.checkbox(&mut self.settings.enable_keyboard_selection_trigger, "Keyboard selection");
        ui.horizontal(|ui| {
            let label = if self.capturing_hotkey {
                "Press a key...".to_string()
            } else {
                self.hotkey_label()
            };
            if ui.button(label).clicked() {
                self.capturing_hotkey = true;
            }
            if ui.button("Clear").clicked() {
                self.settings.hotkey_modifiers = 0;
                self.settings.hotkey_virtual_key = 0;
                self.capturing_hotkey = false;
            }
        });
        ui.separator();
        ui.heading("Result popup");
        ui.horizontal(|ui| {
            ui.label("Placement");
            egui::ComboBox::from_label("  ")
                .selected_text(format!("{:?}", self.settings.popup_placement))
                .show_ui(ui, |ui| {
                    for mode in [
                        config::PopupPlacementMode::BottomRight,
                        config::PopupPlacementMode::NearCursor,
                        config::PopupPlacementMode::NearSelection,
                        config::PopupPlacementMode::NearActionBar,
                    ] {
                        ui.selectable_value(&mut self.settings.popup_placement, mode, format!("{mode:?}"));
                    }
                });
        });
        ui.checkbox(&mut self.settings.popup_auto_close_enabled, "Auto close");
        ui.add(egui::Slider::new(&mut self.settings.popup_auto_close_seconds, 1..=120).text("Seconds"));
        ui.separator();
    }

    fn draw_actions(&mut self, ui: &mut egui::Ui) {
        ui.heading("Actions");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.new_action_name);
            if ui.button("Add preset").clicked() {
                let name = self.new_action_name.trim();
                if name.is_empty() {
                    self.status = "Name is required.".into();
                } else if self.settings.actions.iter().any(|a| a.name.eq_ignore_ascii_case(name)) {
                    self.status = "Duplicate action name.".into();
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

        let mut move_up: Option<usize> = None;
        let mut move_down: Option<usize> = None;
        let mut remove: Option<usize> = None;
        for index in 0..self.settings.actions.len() {
            ui.horizontal(|ui| {
                let action = &mut self.settings.actions[index];
                ui.text_edit_singleline(&mut action.name);
                egui::ComboBox::from_id_salt(format!("action-{index}"))
                    .selected_text(action.result_action.clone())
                    .show_ui(ui, |ui| {
                        for name in ["Replace", "Copy", "Popup", "Browser", "DirectCopy", "Cut", "Paste", "SimulateKey", "SelectAll"] {
                            ui.selectable_value(&mut action.result_action, name.to_string(), name);
                        }
                    });
                let mut selected = action.is_selection_required();
                ui.checkbox(&mut selected, "Sel");
                action.requires_selection = Some(selected);
                ui.checkbox(&mut action.clean_output, "Clean");
                if ui.button("^").clicked() { move_up = Some(index); }
                if ui.button("v").clicked() { move_down = Some(index); }
                if ui.button("x").clicked() { remove = Some(index); }
            });
            ui.horizontal(|ui| {
                let action = &mut self.settings.actions[index];
                ui.label("Prompt");
                ui.text_edit_singleline(&mut action.prompt_format);
            });
        }
        if let Some(i) = move_up {
            if i > 0 { self.settings.actions.swap(i, i - 1); }
        }
        if let Some(i) = move_down {
            if i + 1 < self.settings.actions.len() { self.settings.actions.swap(i, i + 1); }
        }
        if let Some(i) = remove {
            self.settings.actions.remove(i);
        }
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.pack_path);
            if ui.button("Export").clicked() {
                match std::fs::write(&self.pack_path, config::export_actions(&self.settings)) {
                    Ok(()) => self.status = "Actions exported".into(),
                    Err(e) => self.status = format!("Export failed: {e}"),
                }
            }
            if ui.button("Import (merge)").clicked() {
                self.import_pack(false);
            }
            if ui.button("Import (replace)").clicked() {
                self.import_pack(true);
            }
        });
    }

    fn import_pack(&mut self, replace: bool) {
        match std::fs::read_to_string(&self.pack_path) {
            Ok(json) => match config::import_actions(&json, replace, &mut self.settings) {
                Ok(()) => self.status = "Actions imported".into(),
                Err(e) => self.status = e,
            },
            Err(e) => self.status = format!("Import failed: {e}"),
        }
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
                if input.modifiers.ctrl { modifiers |= 0x02; }
                if input.modifiers.alt { modifiers |= 0x01; }
                if input.modifiers.shift { modifiers |= 0x04; }
                let key = input.keys_down.iter().next().copied().or_else(|| {
                    input.events.iter().find_map(|event| match event {
                        egui::Event::Key { key, pressed: true, .. } => Some(*key),
                        _ => None,
                    })
                });
                (modifiers, key)
            });
            if let Some(key) = pressed {
                let vk = key_to_vk(key);
                if vk != 0 {
                    self.settings.hotkey_modifiers = mods;
                    self.settings.hotkey_virtual_key = vk;
                    self.capturing_hotkey = false;
                }
            }
        }

        egui::CentralPanel::default().show(root_ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.draw_general(ui);
                self.draw_actions(ui);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(i18n::text(&self.settings.language, "Str_Save")).clicked() { self.save(); }
                    if ui.button(i18n::text(&self.settings.language, "Str_Cancel")).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui.button("Quit Orbital").clicked() {
                        *self.exit_code.lock().unwrap() = 42;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.label(&self.status);
                ui.horizontal(|ui| {
                    ui.label("Orbital 0.5.3");
                    ui.hyperlink_to("GitHub", "https://github.com/CrowKing63/Orbital");
                });
            });
        });
    }
}
