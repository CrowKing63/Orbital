use tray_icon::{
    menu::Menu, menu::MenuEvent, menu::MenuItem, menu::PredefinedMenuItem, Icon, TrayIcon,
    TrayIconBuilder,
};

fn make_icon() -> Result<Icon, String> {
    const SIZE: u32 = 32;
    let rgba = crate::tray_icon_data::TRAY_ICON_RGBA;
    Icon::from_rgba(rgba.to_vec(), SIZE, SIZE).map_err(|e| format!("icon: {e}"))
}

pub fn build() -> Result<TrayIcon, String> {
    let menu = Menu::new();
    let settings = MenuItem::with_id("settings", "Settings", true, None);
    let restart = MenuItem::with_id("restart", "Restart", true, None);
    let update = MenuItem::with_id("update", "Restart (update)", true, None);
    let quit = MenuItem::with_id("quit", "Exit", true, None);
    menu.append(&settings).map_err(|e| e.to_string())?;
    menu.append(&restart).map_err(|e| e.to_string())?;
    menu.append(&update).map_err(|e| e.to_string())?;
    menu.append(&PredefinedMenuItem::separator()).map_err(|e| e.to_string())?;
    menu.append(&quit).map_err(|e| e.to_string())?;

    TrayIconBuilder::new()
        .with_icon(make_icon()?)
        .with_tooltip("ToastBar")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_menu_on_right_click(true)
        .build()
        .map_err(|e| format!("tray: {e}"))
}

pub fn pump(quit: &mut bool, settings: &mut bool, restart: &mut bool, update: &mut bool) {
    let receiver = tray_icon::TrayIconEvent::receiver();
    while let Ok(ev) = receiver.try_recv() {
        if let tray_icon::TrayIconEvent::DoubleClick {
            button: tray_icon::MouseButton::Left,
            ..
        } = ev
        {
            *settings = true;
        }
    }
    let menu_receiver = MenuEvent::receiver();
    while let Ok(ev) = menu_receiver.try_recv() {
        match ev.id().as_ref() {
            "settings" => *settings = true,
            "restart" => *restart = true,
            "update" => *update = true,
            "quit" => *quit = true,
            _ => {}
        }
    }
}
