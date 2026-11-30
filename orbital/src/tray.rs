use tray_icon::{
    menu::Menu, menu::MenuEvent, menu::MenuItem, menu::PredefinedMenuItem, Icon, TrayIcon,
    TrayIconBuilder,
};

fn make_icon() -> Result<Icon, String> {
    let size = 32u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let cx = size as f32 / 2.0;
    let cy = size as f32 / 2.0;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            if (dx * dx + dy * dy).sqrt() <= 13.0 {
                let i = ((y * size + x) * 4) as usize;
                rgba[i] = 196;
                rgba[i + 1] = 181;
                rgba[i + 2] = 253;
                rgba[i + 3] = 255;
            }
        }
    }
    Icon::from_rgba(rgba, size, size).map_err(|e| format!("icon: {e}"))
}

pub fn build() -> Result<TrayIcon, String> {
    let menu = Menu::new();
    let show = MenuItem::with_id("show_overlay", "Show action bar", true, None);
    let settings = MenuItem::with_id("settings", "Settings", true, None);
    let update = MenuItem::with_id("update", "Restart (update)", true, None);
    let quit = MenuItem::with_id("quit", "Exit", true, None);
    menu.append(&show).map_err(|e| e.to_string())?;
    menu.append(&settings).map_err(|e| e.to_string())?;
    menu.append(&update).map_err(|e| e.to_string())?;
    menu.append(&PredefinedMenuItem::separator()).map_err(|e| e.to_string())?;
    menu.append(&quit).map_err(|e| e.to_string())?;

    TrayIconBuilder::new()
        .with_icon(make_icon()?)
        .with_tooltip("Orbital")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_menu_on_right_click(true)
        .build()
        .map_err(|e| format!("tray: {e}"))
}

pub fn pump(quit: &mut bool, show: &mut bool, settings: &mut bool, update: &mut bool) {
    let receiver = tray_icon::TrayIconEvent::receiver();
    while let Ok(ev) = receiver.try_recv() {
        if let tray_icon::TrayIconEvent::Click {
            button: tray_icon::MouseButton::Left,
            button_state: tray_icon::MouseButtonState::Up,
            ..
        } = ev
        {
            *show = true;
        }
    }
    let menu_receiver = MenuEvent::receiver();
    while let Ok(ev) = menu_receiver.try_recv() {
        match ev.id().as_ref() {
            "show_overlay" => *show = true,
            "settings" => *settings = true,
            "update" => *update = true,
            "quit" => *quit = true,
            _ => {}
        }
    }
}
