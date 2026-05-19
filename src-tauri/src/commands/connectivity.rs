use std::sync::Arc;
use tauri::State;

use crate::error::AppResult;
use crate::service::server_manager::{ConnectivityResult, ServerManager};

type Manager = Arc<ServerManager>;

/// Test connectivity to a server.
#[tauri::command]
pub async fn test_connectivity(
    manager: State<'_, Manager>,
    server_id: u64,
) -> AppResult<ConnectivityResult> {
    manager.test_connectivity(server_id).await
}
