use egui::{
    Color32, CornerRadius, FontId, Key, Pos2, Rect, Sense, Shadow, Stroke, ViewportBuilder, Vec2,
};

pub const PILL_W: f32 = 404.0;
pub const PILL_H: f32 = 48.0;
pub const PILL_RADIUS: u8 = 22;

const PILL_BG: Color32 = Color32::from_rgba_premultiplied(0x30, 0x30, 0x30, 0xD9);
const PILL_BORDER: Color32 = Color32::from_rgba_unmultiplied_const(0xC4, 0xB5, 0xFD, 0xE0);
const GLOW: Color32 = Color32::from_rgba_premultiplied(0xC4, 0xB5, 0xFD, 0x73);
const BTN_FG: Color32 = Color32::from_rgb(0xEF, 0xEF, 0xEF);
const BTN_HOVER_BG: Color32 = Color32::from_rgba_premultiplied(0xC4, 0xB5, 0xFD, 0x30);
const BTN_PRESSED_BG: Color32 = Color32::from_rgba_premultiplied(0xC4, 0xB5, 0xFD, 0x40);
const BTN_HOVER_FG: Color32 = Color32::from_rgb(0xE9, 0xD5, 0xFF);
const DIVIDER: Color32 = Color32::from_rgba_premultiplied(0xC4, 0xB5, 0xFD, 0x44);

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
    }

    pub const GWL_EXSTYLE: i32 = -20;
    pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
}

pub fn run_overlay() {
    let vb = ViewportBuilder::default()
        .with_title("Orbital spike overlay")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_resizable(false)
        .with_maximized(false)
        .with_inner_size(egui::vec2(PILL_W, PILL_H));

    let opts = eframe::NativeOptions {
        viewport: vb,
        ..Default::default()
    };

    let _ = eframe::run_native(
        "orbital-spike-overlay",
        opts,
        Box::new(|cc: &eframe::CreationContext<'_>| Ok(Box::new(SpikeOverlay::new(cc)) as Box<dyn eframe::App>)),
    );
}

struct SpikeOverlay {
    closed: bool,
    hwnd: usize,
}

impl SpikeOverlay {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut hwnd: usize = 0;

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
                    hwnd = w.hwnd.get() as usize;
                }
            }
        }

        Self { closed: false, hwnd }
    }

    #[cfg(target_os = "windows")]
    fn configure_window(&self) {
        let hwnd = self.hwnd as *mut std::os::raw::c_void;
        if hwnd.is_null() { return; }
        unsafe {
            let _hr_shadow = win32_dwm::DwmExtendFrameIntoClientArea(hwnd, &win32_dwm::NO_SHADOW);
            let border_none: u32 = 0xFFFF_FFFE;
            let _hr_border = win32_dwm::DwmSetWindowAttribute(
                hwnd,
                win32_dwm::DWMWA_BORDER_COLOR,
                &border_none as *const _ as *const std::os::raw::c_void,
                4,
            );
            let want = win32_dwm::GetWindowLongPtrW(hwnd, win32_dwm::GWL_EXSTYLE) as u32
                | win32_dwm::WS_EX_NOACTIVATE
                | win32_dwm::WS_EX_TOOLWINDOW;
            let _old_style = win32_dwm::SetWindowLongPtrW(hwnd, win32_dwm::GWL_EXSTYLE, want as isize);

            let dpi = win32_dwm::GetDpiForWindow(hwnd) as f32 / 96.0;
            let w = (PILL_W * dpi).round() as i32;
            let h = (PILL_H * dpi).round() as i32;
            let r = (PILL_RADIUS as f32 * 2.0 * dpi).round() as i32;
            let region = win32_dwm::CreateRoundRectRgn(0, 0, w, h, r, r);
            let _hr_reg = win32_dwm::SetWindowRgn(hwnd, region, 1);
        }
    }
}

impl eframe::App for SpikeOverlay {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "windows")]
        self.configure_window();

        if self.closed || root_ui.input(|i| i.key_pressed(Key::Escape)) {
            self.closed = true;
            root_ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let rect = root_ui.ctx().viewport_rect();

        root_ui.painter().add(
            Shadow {
                offset: [0, 0],
                blur: 18,
                spread: 0,
                color: GLOW,
            }
            .as_shape(rect, CornerRadius::same(PILL_RADIUS)),
        );

        root_ui.painter().rect_filled(rect, CornerRadius::same(PILL_RADIUS), PILL_BG);
        let inset = rect.shrink(2.0);
        root_ui.painter().rect_stroke(
            inset,
            CornerRadius::same(PILL_RADIUS),
            Stroke::new(2.5, PILL_BORDER),
            egui::StrokeKind::Inside,
        );

        let buttons = ["Cut", "LLM", "Copy"];

        let mut widths = Vec::new();
        let mut galleys = Vec::new();
        for text in buttons {
            let galley = root_ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(11.0), BTN_FG);
            let w = (galley.size().x + 20.0).max(44.0);
            widths.push(w);
            galleys.push(galley);
        }
        let gap = 10.0;
        let total = widths.iter().sum::<f32>() + gap * (buttons.len() as f32 - 1.0);

        let content_y = rect.center().y;
        let mut x = rect.min.x + (rect.width() - total) * 0.5;

        let mut close = false;
        for (i, _text) in buttons.iter().enumerate() {
            if i > 0 {
                let gap_start = x;
                x += gap;
                root_ui.painter().vline(
                    gap_start + gap * 0.5,
                    (content_y - 9.0)..=(content_y + 9.0),
                    Stroke::new(1.0, DIVIDER),
                );
            }

            let w = widths[i];
            let btn_x = x;
            let btn_y = content_y - 18.0;
            let btn_rect = Rect::from_min_size(Pos2::new(btn_x, btn_y), Vec2::new(w, 36.0));

            let inner_clicked = root_ui.scope_builder(
                egui::UiBuilder::new().max_rect(btn_rect),
                |ui| {
                    let (_resp_rect, _resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), Sense::click());
                    let resp = ui.response();
                    resp.clicked()
                },
            ).inner;

            let resp_hovered = root_ui.ctx().input(|i| i.pointer.interact_pos().map(|p| btn_rect.contains(p)).unwrap_or(false));

            let pressed = resp_hovered && root_ui.ctx().input(|i| i.pointer.button_down(egui::PointerButton::Primary));

            let fill = if pressed {
                BTN_PRESSED_BG
            } else if resp_hovered {
                BTN_HOVER_BG
            } else {
                Color32::TRANSPARENT
            };

            root_ui.painter().rect_filled(btn_rect, CornerRadius::same(16), fill);

            let text_color = if resp_hovered { BTN_HOVER_FG } else { BTN_FG };
            let galley = &galleys[i];
            let text_pos = Pos2::new(btn_rect.center().x - galley.size().x * 0.5, content_y - galley.size().y * 0.5);
            root_ui.painter().galley(text_pos, galley.clone(), text_color);

            if inner_clicked {
                close = true;
            }

            x += w;
        }

        if close {
            self.closed = true;
            root_ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
