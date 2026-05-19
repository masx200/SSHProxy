use std::sync::Arc;
use tauri::State;

use crate::db::repository::ServerConfig;
use crate::error::AppResult;
use crate::service::server_manager::{
    CreateServerInput, ServerManager, UpdateServerInput,
};

type Manager = Arc<ServerManager>;

/// List all servers.
#[tauri::command]
pub async fn list_servers(manager: State<'_, Manager>) -> AppResult<Vec<ServerConfig>> {
    manager.list_servers().await
}

/// Get a single server by ID.
#[tauri::command]
pub async fn get_server(manager: State<'_, Manager>, id: u64) -> AppResult<ServerConfig> {
    manager.get_server(id).await
}

/// Create a new server.
#[tauri::command]
pub async fn create_server(
    manager: State<'_, Manager>,
    data: CreateServerInput,
) -> AppResult<ServerConfig> {
    manager.create_server(&data).await
}

/// Update an existing server.
#[tauri::command]
pub async fn update_server(
    manager: State<'_, Manager>,
    id: u64,
    data: UpdateServerInput,
) -> AppResult<ServerConfig> {
    manager.update_server(id, &data).await
}

/// Delete a server.
#[tauri::command]
pub async fn delete_server(manager: State<'_, Manager>, id: u64) -> AppResult<()> {
    manager.delete_server(id).await
}
