use egui::{Color32, CornerRadius, FontId, Galley, Key, Pos2, Rect, Sense, Shadow, Stroke, ViewportBuilder, Vec2};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::config::PopupPlacementMode;
use crate::themes::{popup_palette, PopupPalette};

const CARD_RADIUS: u8 = 22;
const TITLE_H: f32 = 44.0;
const BODY_GAP: f32 = 8.0;
const FOOTER_H: f32 = 58.0;
const PAD: f32 = 16.0;

mod win32_dwm {
    use std::os::raw::c_void;

    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmExtendFrameIntoClientArea(
            hwnd: *mut c_void,
            margins: *const DwmMargins,
        ) -> i32;
        pub fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attr: u32,
            data: *const c_void,
            size: u32,
        ) -> i32;
    }

    pub const DWMWA_BORDER_COLOR: u32 = 34;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct DwmMargins {
        pub cx_left_window: i32,
        pub cy_top_window: i32,
        pub cx_right_window: i32,
        pub cy_bottom_window: i32,
    }

    pub const NO_SHADOW: DwmMargins = DwmMargins {
        cx_left_window: -1,
        cy_top_window: -1,
        cx_right_window: -1,
        cy_bottom_window: -1,
    };

    #[link(name = "user32")]
    extern "system" {
        pub fn SetWindowLongPtrW(hwnd: *mut c_void, index: i32, new_style: isize) -> isize;
        pub fn GetWindowLongPtrW(hwnd: *mut c_void, index: i32) -> isize;
        pub fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> isize;
        pub fn SetWindowRgn(hwnd: *mut c_void, hrgn: isize, bredraw: i32) -> i32;
        pub fn GetDpiForWindow(hwnd: *mut c_void) -> u32;
        pub fn GetClientRect(hwnd: *mut c_void, rect: *mut RECT) -> i32;
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct RECT {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    pub const GWL_EXSTYLE: i32 = -20;
    pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
}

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
    #[serde(default)]
    pub theme: crate::config::Theme,
    #[serde(default)]
    pub error: Option<String>,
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
        .with_title("ToastBar result")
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
    let pal = popup_palette(state.theme);
    let app = PopupApp {
        state,
        started: std::time::Instant::now(),
        galley: None,
        sized: false,
        hwnd: 0,
        pal,
    };
    let _ = eframe::run_native(
        "toastbar-popup",
        options,
        Box::new(move |cc: &eframe::CreationContext<'_>| {
            let mut app = app;
            app.attach(cc);
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    );
}

struct PopupApp {
    state: PopupState,
    started: std::time::Instant,
    galley: Option<Arc<Galley>>,
    sized: bool,
    hwnd: usize,
    pal: PopupPalette,
}

impl PopupApp {
    fn attach(&mut self, cc: &eframe::CreationContext<'_>) {
        #[cfg(target_os = "windows")]
        if let Some(window) = cc.winit_window() {
            use winit::platform::windows::WindowExtWindows as _;
            window.set_undecorated_shadow(false);
        }
        #[cfg(target_os = "windows")]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = cc.window_handle() {
                if let RawWindowHandle::Win32(w) = handle.as_raw() {
                    self.hwnd = w.hwnd.get() as usize;
                }
            }
        }
    }

    fn configure_window(&self) {
        let hwnd = self.hwnd as *mut std::os::raw::c_void;
        if hwnd.is_null() {
            return;
        }
        unsafe {
            let _ = win32_dwm::DwmExtendFrameIntoClientArea(hwnd, &win32_dwm::NO_SHADOW);
            let border_none: u32 = 0xFFFF_FFFE;
            let _ = win32_dwm::DwmSetWindowAttribute(
                hwnd,
                win32_dwm::DWMWA_BORDER_COLOR,
                &border_none as *const _ as *const std::os::raw::c_void,
                4,
            );
            let want = win32_dwm::GetWindowLongPtrW(hwnd, win32_dwm::GWL_EXSTYLE) as u32
                | win32_dwm::WS_EX_TOOLWINDOW;
            let _ = win32_dwm::SetWindowLongPtrW(hwnd, win32_dwm::GWL_EXSTYLE, want as isize);
            let mut rc = win32_dwm::RECT::default();
            if win32_dwm::GetClientRect(hwnd, &mut rc) != 0 {
                let w = rc.right - rc.left;
                let h = rc.bottom - rc.top;
                let dpi = win32_dwm::GetDpiForWindow(hwnd) as f32 / 96.0;
                let r = (CARD_RADIUS as f32 * 2.0 * dpi).round() as i32;
                let region = win32_dwm::CreateRoundRectRgn(0, 0, w, h, r, r);
                if region != 0 {
                    let _ = win32_dwm::SetWindowRgn(hwnd, region, 1);
                }
            }
        }
    }
}

impl eframe::App for PopupApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let pal = self.pal;
        self.configure_window();
        if let Some(seconds) = self.state.auto_close_seconds {
            if self.started.elapsed() >= std::time::Duration::from_secs(seconds.max(1) as u64) {
                std::process::exit(0);
            }
        }
        if root_ui.input(|input| input.key_pressed(Key::Escape)) {
            std::process::exit(0);
        }

        let s = root_ui.ctx().pixels_per_point();
        let mut rect = root_ui.ctx().viewport_rect();
        if rect.width() > 5000.0 || rect.height() < 100.0 {
            rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(self.state.width, self.state.height));
        }
        let w = rect.width();
        let h = rect.height();
        let avail_w = w - PAD * 2.0;

        if self.galley.is_none() {
            let g = root_ui.painter().layout(
                self.state.text.clone(),
                FontId::proportional(14.0),
                pal.body_fg,
                avail_w,
            );
            self.galley = Some(g);
        }
        if !self.sized {
            let body_h = self.galley.as_ref().unwrap().rect.size().y;
            let needed = TITLE_H + BODY_GAP + body_h + FOOTER_H;
            let elapsed_ms = self.started.elapsed().as_millis();
            if elapsed_ms >= 100 {
                let wa = work_area();
                let avail_top = wa.top as f32 / s + 4.0;
                let avail_bottom = wa.bottom as f32 / s - 8.0;
                let max_fittable = (avail_bottom - avail_top).max(60.0);
                let new_h = needed.min(max_fittable);
                if new_h > h {
                    let mut top = self.state.y as f32;
                    if top + new_h > avail_bottom {
                        top = (avail_bottom - new_h).max(avail_top);
                        root_ui.ctx().send_viewport_cmd(egui::ViewportCommand::OuterPosition(
                            Pos2::new(self.state.x as f32, top),
                        ));
                    }
                    root_ui
                        .ctx()
                        .send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, new_h)));
                }
                if needed <= h || elapsed_ms >= 1000 {
                    self.sized = true;
                }
            }
        }

        root_ui.painter().add(
            Shadow {
                offset: [0, 0],
                blur: 18,
                spread: 0,
                color: pal.glow,
            }
            .as_shape(rect, CornerRadius::same(CARD_RADIUS)),
        );
        root_ui
            .painter()
            .rect_filled(rect, CornerRadius::same(CARD_RADIUS), pal.card_bg);
        let inset = rect.shrink(2.0);
        root_ui.painter().rect_stroke(
            inset,
            CornerRadius::same(CARD_RADIUS),
            Stroke::new(1.5, pal.border),
            egui::StrokeKind::Inside,
        );

        let title_is_error = self.state.error.is_some();
        root_ui.painter().text(
            Pos2::new(PAD, 14.0),
            egui::Align2::LEFT_TOP,
            if title_is_error { "Error" } else { "Result" },
            FontId::proportional(13.0),
            if title_is_error { pal.error_fg } else { pal.title_fg },
        );

        let body_rect = Rect::from_min_size(
            Pos2::new(PAD, TITLE_H),
            Vec2::new(avail_w, (h - TITLE_H - BODY_GAP - FOOTER_H).max(20.0)),
        );
        let body_h_now = self.galley.as_ref().map(|g| g.rect.size().y).unwrap_or(0.0);
        let body_limit = (h - TITLE_H - BODY_GAP - FOOTER_H).max(20.0);
        root_ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
            if body_h_now > body_limit {
                egui::ScrollArea::vertical()
                    .id_salt("popup_body")
                    .max_height(body_limit)
                    .show(ui, |ui| {
                        if let Some(galley) = self.galley.clone() {
                            let (_id, rect) = ui.allocate_space(galley.rect.size());
                            ui.painter().galley(rect.min, galley, pal.body_fg);
                        }
                    });
            } else if let Some(galley) = self.galley.clone() {
                ui.painter().galley(ui.max_rect().min, galley, pal.body_fg);
            }
        });

        let copy_galley = root_ui
            .painter()
            .layout_no_wrap("Copy".to_string(), FontId::proportional(11.0), pal.button_fg);
        let close_galley = root_ui
            .painter()
            .layout_no_wrap("Close".to_string(), FontId::proportional(11.0), pal.button_fg);
        let btn_pad = 20.0;
        let w_copy = copy_galley.size().x + btn_pad;
        let w_close = close_galley.size().x + btn_pad;
        let btn_gap = 10.0;
        let total = w_copy + btn_gap + w_close;
        let btn_h = 36.0;
        let footer_cy = h - FOOTER_H / 2.0;
        let x_copy = rect.max.x - PAD - total;

        if footer_cy > TITLE_H {
            root_ui.painter().vline(
                x_copy + w_copy + btn_gap * 0.5,
                (footer_cy - 7.0)..=(footer_cy + 7.0),
                Stroke::new(1.0, pal.divider),
            );
        }

        let copy_rect = Rect::from_center_size(Pos2::new(x_copy + w_copy * 0.5, footer_cy), Vec2::new(w_copy, btn_h));
        if draw_footer_button(root_ui, copy_rect, &copy_galley, pal) {
            crate::clipboard::copy_to_clipboard(&self.state.text);
        }
        let close_rect = Rect::from_center_size(
            Pos2::new(x_copy + w_copy + btn_gap + w_close * 0.5, footer_cy),
            Vec2::new(w_close, btn_h),
        );
        if draw_footer_button(root_ui, close_rect, &close_galley, pal) {
            std::process::exit(0);
        }

        root_ui.ctx().request_repaint();
    }
}

fn draw_footer_button(
    root_ui: &mut egui::Ui,
    btn_rect: Rect,
    galley: &Arc<Galley>,
    pal: PopupPalette,
) -> bool {
    let clicked = root_ui
        .scope_builder(egui::UiBuilder::new().max_rect(btn_rect), |ui| {
            let (_rect, resp) = ui.allocate_exact_size(btn_rect.size(), Sense::click());
            resp.clicked()
        })
        .inner;
    let hovered = root_ui.input(|input| {
        input
            .pointer
            .interact_pos()
            .map(|p| btn_rect.contains(p))
            .unwrap_or(false)
    });
    let pressed = hovered
        && root_ui.input(|input| input.pointer.button_down(egui::PointerButton::Primary));
    let fill = if pressed {
        pal.button_pressed_bg
    } else if hovered {
        pal.button_hover_bg
    } else {
        Color32::TRANSPARENT
    };
    root_ui
        .painter()
        .rect_filled(btn_rect, CornerRadius::same(16), fill);
    let text_color = if hovered { pal.button_hover_fg } else { pal.button_fg };
    let pos = Pos2::new(
        btn_rect.center().x - galley.size().x * 0.5,
        btn_rect.center().y - galley.size().y * 0.5,
    );
    root_ui.painter().galley(pos, galley.clone(), text_color);
    clicked
}
