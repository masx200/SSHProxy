use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    App, Manager,
};

/// Setup the system tray icon with a context menu.
pub fn setup_tray(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    let show_item = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
    let disconnect_item = MenuItem::with_id(app, "disconnect_all", "全部断开", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_item, &disconnect_item, &quit_item])?;

    let _tray = TrayIconBuilder::with_id("main-tray")
        .icon(app.default_window_icon().cloned().unwrap())
        .menu(&menu)
        .tooltip("SSHProxy v3")
        .on_menu_event(move |app, event| {
            match event.id.as_ref() {
                "show" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
                "disconnect_all" => {
                    // Stop all proxies via the proxy manager
                    let proxy_manager = app.state::<std::sync::Arc<crate::service::proxy_manager::ProxyManager>>();
                    let proxy_mgr = proxy_manager.inner().clone();
                    tokio::spawn(async move {
                        if let Err(e) = proxy_mgr.stop_all().await {
                            tracing::error!(error = %e, "Failed to stop all proxies from tray");
                        }
                    });
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .build(app)?;

    Ok(())
}
