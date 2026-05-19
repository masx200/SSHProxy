#![allow(dead_code)]

use tauri::Manager;

/// Initialize tracing subscriber for debug output.
fn init_tracing() {
    use tracing_subscriber::EnvFilter;
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
}

mod commands;
mod crypto;
mod db;
mod error;
mod proxy;
mod service;
mod ssh;
mod tray;
mod worker;

use commands::{connectivity, proxy as proxy_cmds, server, settings};
use service::proxy_manager::ProxyManager;
use service::server_manager::ServerManager;
use service::traffic_stats::TrafficStatsService;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_tracing();
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            // Initialize database
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app data directory");
            std::fs::create_dir_all(&app_data_dir)
                .expect("Failed to create app data directory");

            tracing::info!("SSHProxy starting, app_data_dir: {:?}", app_data_dir);
            let db_path = app_data_dir.join("sshproxy.db");
            let db = db::repository::DbRepository::new(&db_path)
                .expect("Failed to initialize database");

            // Initialize crypto service
            let crypto = crypto::CryptoService::new()
                .expect("Failed to initialize crypto service");

            // Initialize server manager
            let server_manager = ServerManager::new(
                std::sync::Arc::new(tokio::sync::Mutex::new(db)),
                crypto,
            );
            app.manage(std::sync::Arc::new(server_manager));

            // Initialize proxy manager
            let proxy_manager = ProxyManager::new(app.handle().clone());
            app.manage(std::sync::Arc::new(proxy_manager));

            // Initialize traffic stats service
            let traffic_service = TrafficStatsService::new(app.handle().clone());
            app.manage(std::sync::Arc::new(traffic_service));

            // Setup system tray
            tray::setup_tray(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Server commands
            server::list_servers,
            server::get_server,
            server::create_server,
            server::update_server,
            server::delete_server,
            // Proxy commands
            proxy_cmds::start_proxy,
            proxy_cmds::stop_proxy,
            proxy_cmds::stop_all_proxies,
            proxy_cmds::get_proxy_state,
            proxy_cmds::get_all_proxy_states,
            proxy_cmds::get_traffic,
            proxy_cmds::failover_proxy,
            // Settings commands
            settings::get_settings,
            settings::save_settings,
            // Connectivity commands
            connectivity::test_connectivity,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
