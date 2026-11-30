use tray_icon::{menu::Menu, menu::MenuItem, menu::MenuEvent, menu::PredefinedMenuItem, Icon, TrayIconBuilder};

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

pub fn build() -> Result<tray_icon::TrayIcon, String> {
    let icon = make_icon()?;

    let menu = Menu::new();
    let show_overlay = MenuItem::with_id("show_overlay", "Show Overlay", true, None);
    let quit = MenuItem::with_id("quit", "Quit", true, None);
    menu.append(&show_overlay).map_err(|e| format!("append show_overlay: {e}"))?;
    menu.append(&PredefinedMenuItem::separator()).map_err(|e| format!("append sep: {e}"))?;
    menu.append(&quit).map_err(|e| format!("append quit: {e}"))?;

    let tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("Orbital spike")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_menu_on_right_click(true)
        .build()
        .map_err(|e| format!("tray: {e}"))?;

    Ok(tray)
}

pub fn pump(quit: &mut bool, show_overlay: &mut bool) {
    let receiver = tray_icon::TrayIconEvent::receiver();
    while let Ok(ev) = receiver.try_recv() {
        match ev {
            tray_icon::TrayIconEvent::Click {
                button: tray_icon::MouseButton::Left,
                button_state: tray_icon::MouseButtonState::Up,
                ..
            } => {
                *show_overlay = true;
            }
            _ => {}
        }
    }

    let menu_receiver = MenuEvent::receiver();
    while let Ok(ev) = menu_receiver.try_recv() {
        let id = ev.id().as_ref().to_string();
        if id == "show_overlay" {
            *show_overlay = true;
        } else if id == "quit" {
            *quit = true;
        }
    }
}
