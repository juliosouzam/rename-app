use crate::watcher;
use tauri::{
    image::Image,
    menu::{MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

pub fn setup_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let show_item = MenuItemBuilder::with_id("show", "Abrir").build(app)?;
    let toggle_item = MenuItemBuilder::with_id("toggle", "Iniciar Monitoramento").build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", "Sair").build(app)?;

    let menu = MenuBuilder::new(app)
        .items(&[&show_item, &toggle_item, &quit_item])
        .build()?;

    let icon = app.default_window_icon().cloned().unwrap_or_else(|| {
        Image::new_owned(vec![0; 32 * 32 * 4], 32, 32)
    });

    let _tray = TrayIconBuilder::new()
        .icon(icon)
        .tooltip("Renomeador de Arquivos")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "toggle" => {
                let app_handle = app.clone();
                if watcher::is_monitoring() {
                    let _ = watcher::stop_monitoring();
                } else {
                    let _ = watcher::start_monitoring(app_handle);
                }
            }
            "quit" => {
                let _ = watcher::stop_monitoring();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if let Some(window) = tray.app_handle().get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .build(app)?;

    Ok(())
}

