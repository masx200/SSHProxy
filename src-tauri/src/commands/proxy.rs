use std::sync::Arc;
use std::collections::HashMap;
use tauri::State;

use crate::error::{AppError, AppResult};
use crate::service::proxy_manager::ProxyManager;
use crate::service::server_manager::ServerManager;
use crate::service::traffic_stats::TrafficSnapshot;
use crate::worker::proxy_worker::ProxyWorkerState;

type ProxyMgr = Arc<ProxyManager>;
type ServerMgr = Arc<ServerManager>;

/// Start a proxy for the given server.
#[tauri::command]
pub async fn start_proxy(
    proxy_mgr: State<'_, ProxyMgr>,
    server_mgr: State<'_, ServerMgr>,
    server_id: u64,
) -> AppResult<()> {
    tracing::info!(server_id, "start_proxy command received");
    let result = proxy_mgr.start_proxy(server_id, &server_mgr).await;
    match &result {
        Ok(()) => tracing::info!(server_id, "start_proxy command succeeded"),
        Err(e) => tracing::error!(server_id, error = %e, "start_proxy command failed"),
    }
    result
}

/// Stop a proxy for the given server.
#[tauri::command]
pub async fn stop_proxy(proxy_mgr: State<'_, ProxyMgr>, server_id: u64) -> AppResult<()> {
    tracing::info!(server_id, "stop_proxy command received");
    let result = proxy_mgr.stop_proxy(server_id).await;
    match &result {
        Ok(()) => tracing::info!(server_id, "stop_proxy command succeeded"),
        Err(e) => tracing::error!(server_id, error = %e, "stop_proxy command failed"),
    }
    result
}

/// Stop all running proxies.
#[tauri::command]
pub async fn stop_all_proxies(proxy_mgr: State<'_, ProxyMgr>) -> AppResult<()> {
    proxy_mgr.stop_all().await
}

/// Get the state of a specific proxy worker.
#[tauri::command]
pub async fn get_proxy_state(
    proxy_mgr: State<'_, ProxyMgr>,
    server_id: u64,
) -> AppResult<ProxyWorkerState> {
    proxy_mgr
        .get_state(server_id)
        .ok_or(AppError::WorkerNotRunning(server_id))
}

/// Get all proxy states.
#[tauri::command]
pub async fn get_all_proxy_states(
    proxy_mgr: State<'_, ProxyMgr>,
) -> AppResult<HashMap<u64, ProxyWorkerState>> {
    Ok(proxy_mgr.get_all_states())
}

/// Get traffic stats for a specific server.
#[tauri::command]
pub async fn get_traffic(
    proxy_mgr: State<'_, ProxyMgr>,
    server_id: u64,
) -> AppResult<TrafficSnapshot> {
    proxy_mgr
        .get_traffic(server_id)
        .ok_or(AppError::WorkerNotRunning(server_id))
}

/// Perform failover for a proxy.
#[tauri::command]
pub async fn failover_proxy(
    proxy_mgr: State<'_, ProxyMgr>,
    server_mgr: State<'_, ServerMgr>,
    server_id: u64,
) -> AppResult<()> {
    proxy_mgr.failover(server_id, &server_mgr).await
}
