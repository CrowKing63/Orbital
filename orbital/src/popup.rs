use egui::{Color32, CornerRadius, FontId, Key, Pos2, Rect, Stroke, ViewportBuilder, Vec2};
use serde::{Deserialize, Serialize};

use crate::config::PopupPlacementMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RectData {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RectData {
    pub fn valid(self) -> bool {
        self.right > self.left && self.bottom > self.top
    }

    pub fn width(self) -> i32 {
        self.right - self.left
    }

    pub fn height(self) -> i32 {
        self.bottom - self.top
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PopupState {
    pub text: String,
    pub mode: PopupPlacementMode,
    pub cursor: (i32, i32),
    pub selection: Option<RectData>,
    pub action_bar: Option<RectData>,
    pub x: i32,
    pub y: i32,
    pub width: f32,
    pub height: f32,
    pub auto_close_seconds: Option<i32>,
}

pub fn calculate_position(
    mode: PopupPlacementMode,
    cursor: (i32, i32),
    selection: Option<RectData>,
    action_bar: Option<RectData>,
    work_area: RectData,
    size: (i32, i32),
) -> (i32, i32) {
    let near_cursor = (cursor.0 + 12, cursor.1 + 12);
    let preferred = match mode {
        PopupPlacementMode::BottomRight => (
            work_area.right - size.0 - 20,
            work_area.bottom - size.1 - 20,
        ),
        PopupPlacementMode::NearCursor => near_cursor,
        PopupPlacementMode::NearSelection => match selection {
            Some(rect) if rect.valid() => {
                let above = rect.top - size.1 - 10;
                if above >= 0 {
                    (rect.left, above)
                } else {
                    (rect.left, rect.bottom + 10)
                }
            }
            _ => near_cursor,
        },
        PopupPlacementMode::NearActionBar => match action_bar {
            Some(rect) if rect.valid() => (rect.left, rect.bottom + 10),
            _ => near_cursor,
        },
    };
    clamp(preferred, work_area, size)
}

pub fn clamp(preferred: (i32, i32), work_area: RectData, size: (i32, i32)) -> (i32, i32) {
    let max_x = work_area.right - size.0 - 4;
    let max_y = work_area.bottom - size.1 - 4;
    (
        (work_area.left + 4).max(preferred.0.min(max_x)),
        (work_area.top + 4).max(preferred.1.min(max_y)),
    )
}

pub fn work_area() -> RectData {
    let mut rect = windows::Win32::Foundation::RECT::default();
    let ok = unsafe {
        windows::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
            windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_ACTION(0x0030),
            0,
            Some(&mut rect as *mut _ as *mut core::ffi::c_void),
            windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if ok.is_ok() {
        RectData {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    } else {
        RectData {
            left: 0,
            top: 0,
            right: unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
                    windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN,
                )
            },
            bottom: unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
                    windows::Win32::UI::WindowsAndMessaging::SM_CYSCREEN,
                )
            },
        }
    }
}

pub fn run(state: PopupState) {
    let vb = ViewportBuilder::default()
        .with_title("Orbital result")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_resizable(false)
        .with_position((state.x as f32, state.y as f32))
        .with_inner_size(egui::vec2(state.width, state.height));
    let options = eframe::NativeOptions {
        viewport: vb,
        ..Default::default()
    };
    let _ = eframe::run_native(
        "orbital-popup",
        options,
        Box::new(move |cc: &eframe::CreationContext<'_>| {
            let _ = cc;
            Ok(Box::new(PopupApp::new(state)) as Box<dyn eframe::App>)
        }),
    );
}

struct PopupApp {
    state: PopupState,
    started: std::time::Instant,
    closed: bool,
}

impl PopupApp {
    fn new(state: PopupState) -> Self {
        Self {
            state,
            started: std::time::Instant::now(),
            closed: false,
        }
    }

    fn close(root_ui: &mut egui::Ui) {
        root_ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl eframe::App for PopupApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.closed {
            return;
        }
        if let Some(seconds) = self.state.auto_close_seconds {
            if self.started.elapsed() >= std::time::Duration::from_secs(seconds.max(1) as u64) {
                self.closed = true;
                Self::close(root_ui);
                return;
            }
        }
        if root_ui.input(|input| input.key_pressed(Key::Escape)) {
            self.closed = true;
            Self::close(root_ui);
            return;
        }
        let rect = root_ui.ctx().viewport_rect();
        root_ui.painter().rect_filled(
            rect,
            CornerRadius::same(12),
            Color32::from_rgba_premultiplied(0x20, 0x20, 0x20, 0xF2),
        );
        root_ui.painter().rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(12),
            Stroke::new(1.5, Color32::from_rgb(0xC4, 0xB5, 0xFD)),
            egui::StrokeKind::Inside,
        );
        root_ui.painter().text(
            Pos2::new(rect.min.x + 16.0, rect.min.y + 14.0),
            egui::Align2::LEFT_TOP,
            "Result",
            FontId::proportional(13.0),
            Color32::from_rgb(0xC4, 0xB5, 0xFD),
        );
        root_ui.painter().text(
            Pos2::new(rect.min.x + 16.0, rect.min.y + 38.0),
            egui::Align2::LEFT_TOP,
            &self.state.text,
            FontId::proportional(14.0),
            Color32::from_rgb(0xF3, 0xF3, 0xF3),
        );
        root_ui.scope_builder(
            egui::UiBuilder::new().max_rect(Rect::from_min_size(
                Pos2::new(rect.max.x - 116.0, rect.max.y - 38.0),
                Vec2::new(100.0, 28.0),
            )),
            |ui| {
                if ui.button("Copy").clicked() {
                    crate::clipboard::copy_to_clipboard(&self.state.text);
                }
                if ui.button("Close").clicked() {
                    self.closed = true;
                    Self::close(ui);
                }
            },
        );
    }
}
