use egui::{Color32, CornerRadius, FontId, Key, Pos2, Shadow, Stroke, ViewportBuilder};
use serde::{Deserialize, Serialize};

use crate::themes::{popup_palette, PopupPalette};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessingState {
    pub x: i32,
    pub y: i32,
    pub width: f32,
    pub height: f32,
    pub text: String,
    #[serde(default)]
    pub theme: crate::config::Theme,
}

const PILL_RADIUS: u8 = 20;

mod win32_dwm {
    use std::os::raw::c_void;

    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmExtendFrameIntoClientArea(hwnd: *mut c_void, margins: *const DwmMargins) -> i32;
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
    }

    pub const GWL_EXSTYLE: i32 = -20;
    pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
}

pub fn run_processing(state: ProcessingState, dismiss_path: std::path::PathBuf) {
    let vb = ViewportBuilder::default()
        .with_title("ToastBar processing")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_resizable(false)
        .with_maximized(false)
        .with_position((state.x as f32, state.y as f32))
        .with_inner_size(egui::vec2(state.width, state.height));

    let opts = eframe::NativeOptions {
        viewport: vb,
        ..Default::default()
    };

    let app = ProcessingApp::new(state, dismiss_path);
    let _ = eframe::run_native(
        "toastbar-processing",
        opts,
        Box::new(move |cc: &eframe::CreationContext<'_>| {
            let mut app = app;
            app.attach(cc);
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    );
}

struct ProcessingApp {
    state: ProcessingState,
    dismiss_path: std::path::PathBuf,
    closed: bool,
    hwnd: usize,
    started: std::time::Instant,
    pal: PopupPalette,
}

impl ProcessingApp {
    fn new(state: ProcessingState, dismiss_path: std::path::PathBuf) -> Self {
        let pal = popup_palette(state.theme);
        Self {
            state,
            dismiss_path,
            closed: false,
            hwnd: 0,
            started: std::time::Instant::now(),
            pal,
        }
    }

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
                | win32_dwm::WS_EX_NOACTIVATE
                | win32_dwm::WS_EX_TOOLWINDOW;
            let _ = win32_dwm::SetWindowLongPtrW(hwnd, win32_dwm::GWL_EXSTYLE, want as isize);
            let dpi = win32_dwm::GetDpiForWindow(hwnd) as f32 / 96.0;
            let w = (self.state.width * dpi).round() as i32;
            let h = (self.state.height * dpi).round() as i32;
            let r = (PILL_RADIUS as f32 * 2.0 * dpi).round() as i32;
            let region = win32_dwm::CreateRoundRectRgn(0, 0, w, h, r, r);
            let _ = win32_dwm::SetWindowRgn(hwnd, region, 1);
        }
    }

    fn close(&mut self, root_ui: &mut egui::Ui) {
        if self.closed {
            return;
        }
        self.closed = true;
        root_ui
            .ctx()
            .send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl eframe::App for ProcessingApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.configure_window();
        root_ui
            .ctx()
            .request_repaint_after(std::time::Duration::from_millis(50));
        if self.dismiss_path.exists() {
            crate::trace::log("processing pill dismiss flag detected");
            let _ = std::fs::remove_file(&self.dismiss_path);
            self.close(root_ui);
            return;
        }
        if self.closed {
            return;
        }
        if self.started.elapsed().as_secs_f32() > 180.0 {
            crate::trace::log("processing pill: timeout, closing");
            self.close(root_ui);
            return;
        }
        if root_ui.input(|input| input.key_pressed(Key::Escape)) {
            crate::trace::log("processing pill escape pressed");
            self.close(root_ui);
            return;
        }

        let pal = self.pal;
        let rect = root_ui.ctx().viewport_rect();

        root_ui.painter().add(
            Shadow {
                offset: [0, 0],
                blur: 18,
                spread: 0,
                color: pal.glow,
            }
            .as_shape(rect, CornerRadius::same(PILL_RADIUS)),
        );
        root_ui
            .painter()
            .rect_filled(rect, CornerRadius::same(PILL_RADIUS), pal.card_bg);
        let inset = rect.shrink(2.0);
        root_ui.painter().rect_stroke(
            inset,
            CornerRadius::same(PILL_RADIUS),
            Stroke::new(1.5, pal.border),
            egui::StrokeKind::Inside,
        );

        let t = self.started.elapsed().as_secs_f32();
        let cy = rect.center().y;
        let cx = rect.min.x + 22.0;
        let radius = 7.0;
        for i in 0..5 {
            let phase = t * 5.0 + i as f32 * (std::f32::consts::TAU / 5.0);
            let x = cx + phase.cos() * radius;
            let y = cy + phase.sin() * radius;
            let brightness = 0.35
                + 0.65 * (0.5 + 0.5 * (t * 5.0 - i as f32 * (std::f32::consts::TAU / 5.0)).cos());
            let color =
                Color32::from_rgba_premultiplied(0xC4, 0xB5, 0xFD, (brightness * 255.0) as u8);
            root_ui.painter().circle_filled(Pos2::new(x, y), 2.2, color);
        }

        let text_x = cx + 22.0;
        let galley = root_ui.painter().layout_no_wrap(
            self.state.text.clone(),
            FontId::proportional(11.0),
            pal.body_fg,
        );
        let text_pos = Pos2::new(text_x, cy - galley.size().y * 0.5);
        root_ui.painter().galley(text_pos, galley, pal.body_fg);
    }
}
