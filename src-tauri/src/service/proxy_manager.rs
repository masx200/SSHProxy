use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::RwLock;
use tauri::{AppHandle, Emitter};

use crate::error::{AppError, AppResult};
use crate::service::server_manager::ServerManager;
use crate::service::traffic_stats::TrafficSnapshot;
use crate::worker::proxy_worker::{ProxyWorker, ProxyWorkerState};

/// Manages multiple ProxyWorkers and handles failover logic.
pub struct ProxyManager {
    workers: RwLock<HashMap<u64, Arc<ProxyWorker>>>,
    app_handle: AppHandle,
    failover_counts: RwLock<HashMap<u64, u32>>,
}

impl ProxyManager {
    /// Create a new ProxyManager.
    pub fn new(app_handle: AppHandle) -> Self {
        Self {
            workers: RwLock::new(HashMap::new()),
            app_handle,
            failover_counts: RwLock::new(HashMap::new()),
        }
    }

    /// Start a proxy for the given server.
    pub async fn start_proxy(
        &self,
        server_id: u64,
        server_manager: &ServerManager,
    ) -> AppResult<()> {
        // Check if already running
        {
            let workers = self.workers.read();
            if workers.contains_key(&server_id) {
                return Err(AppError::General(format!(
                    "Proxy already running for server {}",
                    server_id
                )));
            }
        }

        // Get server config and create SSH client
        let config = server_manager.get_server(server_id).await?;
        let ssh_client = server_manager.create_ssh_client(&config)?;
        let settings = server_manager.get_settings().await?;

        let worker = Arc::new(ProxyWorker::new(
            ssh_client,
            settings,
            self.app_handle.clone(),
        ));

        worker.start().await?;

        // Store the worker
        self.workers.write().insert(server_id, worker);

        Ok(())
    }

    /// Stop a proxy for the given server.
    pub async fn stop_proxy(&self, server_id: u64) -> AppResult<()> {
        let worker = {
            let mut workers = self.workers.write();
            workers
                .remove(&server_id)
                .ok_or(AppError::WorkerNotRunning(server_id))?
        };

        worker.stop().await?;
        Ok(())
    }

    /// Stop all running proxies.
    pub async fn stop_all(&self) -> AppResult<()> {
        let workers: Vec<Arc<ProxyWorker>> = {
            let mut workers = self.workers.write();
            let removed: Vec<Arc<ProxyWorker>> = workers.drain().map(|(_, v)| v).collect();
            removed
        };

        for worker in workers {
            if let Err(e) = worker.stop().await {
                tracing::error!(
                    server_id = worker.server_id(),
                    error = %e,
                    "Failed to stop proxy worker"
                );
            }
        }

        Ok(())
    }

    /// Get the state of a specific proxy worker.
    pub fn get_state(&self, server_id: u64) -> Option<ProxyWorkerState> {
        let workers = self.workers.read();
        workers.get(&server_id).map(|w| w.get_state())
    }

    /// Get all proxy states.
    pub fn get_all_states(&self) -> HashMap<u64, ProxyWorkerState> {
        let workers = self.workers.read();
        workers.iter().map(|(id, w)| (*id, w.get_state())).collect()
    }

    /// Get traffic stats for a specific server.
    pub fn get_traffic(&self, server_id: u64) -> Option<TrafficSnapshot> {
        let workers = self.workers.read();
        workers.get(&server_id).map(|w| w.get_traffic())
    }

    /// Perform failover from one server to another.
    pub async fn failover(
        &self,
        from_server_id: u64,
        server_manager: &ServerManager,
    ) -> AppResult<()> {
        let settings = server_manager.get_settings().await?;

        if !settings.failover_enabled {
            return Err(AppError::General("Failover is disabled".to_string()));
        }

        // Get current failover count
        let failover_count = {
            let counts = self.failover_counts.read();
            *counts.get(&from_server_id).unwrap_or(&0)
        };

        if failover_count >= settings.failover_threshold {
            // Exhausted all failover attempts
            let payload = serde_json::json!({
                "server_id": from_server_id,
            });
            let _ = self.app_handle.emit("proxy:failover_exhausted", &payload);
            return Err(AppError::General(
                "Failover threshold reached, no more servers to try".to_string(),
            ));
        }

        // Increment failover count
        {
            let mut counts = self.failover_counts.write();
            *counts.entry(from_server_id).or_insert(0) += 1;
        }

        // Get list of servers to find the next one
        let servers = server_manager.list_servers().await?;
        let current_index = servers.iter().position(|s| s.id == from_server_id);

        let next_server = match current_index {
            Some(idx) => {
                // Try the next server in the list
                let next_idx = (idx + 1) % servers.len();
                if next_idx == idx {
                    None // Only one server
                } else {
                    Some(&servers[next_idx])
                }
            }
            None => servers.first(),
        };

        if let Some(next) = next_server {
            // Stop the current proxy
            if let Err(e) = self.stop_proxy(from_server_id).await {
                tracing::warn!(error = %e, "Failed to stop proxy during failover");
            }

            // Start the new proxy
            self.start_proxy(next.id, server_manager).await?;

            // Emit failover event
            let payload = serde_json::json!({
                "from_id": from_server_id,
                "to_id": next.id,
            });
            let _ = self.app_handle.emit("proxy:failover", &payload);

            tracing::info!(
                from_id = from_server_id,
                to_id = next.id,
                "Failover completed"
            );
        }

        Ok(())
    }
}
