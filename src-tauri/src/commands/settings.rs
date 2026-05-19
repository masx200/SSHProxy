use std::sync::Arc;
use tauri::State;

use crate::db::repository::AppSettings;
use crate::error::AppResult;
use crate::service::server_manager::ServerManager;

type Manager = Arc<ServerManager>;

/// Get application settings.
#[tauri::command]
pub async fn get_settings(manager: State<'_, Manager>) -> AppResult<AppSettings> {
    manager.get_settings().await
}

/// Save application settings.
#[tauri::command]
pub async fn save_settings(manager: State<'_, Manager>, settings: AppSettings) -> AppResult<()> {
    manager.save_settings(&settings).await
}
