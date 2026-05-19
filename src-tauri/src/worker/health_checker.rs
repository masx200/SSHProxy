use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::db::repository::AppSettings;
use crate::service::traffic_stats::TrafficCounter;
use crate::ssh::client::SshClient;

/// Result of a single health check.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum HealthCheckResult {
    Healthy,
    Unhealthy,
    SkippedActiveTraffic,
}

/// Health checker that monitors SSH connection health and triggers reconnection.
pub struct HealthChecker {
    ssh_client: Arc<SshClient>,
    traffic_counter: Arc<TrafficCounter>,
    settings: AppSettings,
    consecutive_failures: Arc<std::sync::atomic::AtomicU32>,
    cancel_token: Arc<tokio_util::sync::CancellationToken>,
}

impl HealthChecker {
    pub fn new(
        ssh_client: Arc<SshClient>,
        traffic_counter: Arc<TrafficCounter>,
        settings: AppSettings,
    ) -> Self {
        Self {
            ssh_client,
            traffic_counter,
            settings,
            consecutive_failures: Arc::new(std::sync::atomic::AtomicU32::new(0)),
            cancel_token: Arc::new(tokio_util::sync::CancellationToken::new()),
        }
    }

    pub fn start_check_loop(&self, reconnect_signal: watch::Sender<bool>) -> tokio::task::JoinHandle<()> {
        let ssh_client = self.ssh_client.clone();
        let traffic_counter = self.traffic_counter.clone();
        let settings = self.settings.clone();
        let consecutive_failures = self.consecutive_failures.clone();
        let cancel_token = self.cancel_token.clone();

        tokio::spawn(async move {
            let interval = Duration::from_secs(settings.health_check_interval_secs as u64);

            loop {
                tokio::select! {
                    _ = tokio::time::sleep(interval) => {}
                    _ = cancel_token.cancelled() => {
                        tracing::info!("Health check loop cancelled");
                        break;
                    }
                }

                // Step 1: Active traffic exemption
                if settings.active_traffic_exempt && traffic_counter.has_active_traffic() {
                    consecutive_failures.store(0, std::sync::atomic::Ordering::Relaxed);
                    tracing::debug!(server = ssh_client.server_name(), "Health check skipped due to active traffic");
                    continue;
                }

                // Step 2: TCP-level health check
                let tcp_ok = ssh_client.check_health_tcp().await;
                if !tcp_ok {
                    let failures = consecutive_failures.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                    tracing::warn!(server = ssh_client.server_name(), consecutive_failures = failures, "Health check failed (TCP)");
                    
                    if failures >= settings.consecutive_failure_threshold {
                        tracing::error!(server = ssh_client.server_name(), "Connection deemed dead after {} failures", failures);
                        
                        // Verify server reachability before reconnecting
                        if ssh_client.verify_server_reachable().await {
                            let _ = reconnect_signal.send(true);
                            consecutive_failures.store(0, std::sync::atomic::Ordering::Relaxed);
                        } else {
                            tracing::warn!(server = ssh_client.server_name(), "Server unreachable, will retry");
                        }
                    }
                    continue;
                }

                // Step 3: SSH channel check with timeout
                let channel_ok = tokio::time::timeout(
                    Duration::from_secs(10),
                    ssh_client.open_channel("127.0.0.1", 1),
                ).await;

                match channel_ok {
                    Ok(Ok(_)) => {
                        consecutive_failures.store(0, std::sync::atomic::Ordering::Relaxed);
                    }
                    Ok(Err(_)) => {
                        // Channel open failed - double check TCP
                        if ssh_client.check_health_tcp().await {
                            consecutive_failures.store(0, std::sync::atomic::Ordering::Relaxed);
                        } else {
                            let failures = consecutive_failures.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                            tracing::warn!(server = ssh_client.server_name(), consecutive_failures = failures, "Health check failed (SSH channel)");
                            
                            if failures >= settings.consecutive_failure_threshold
                                && ssh_client.verify_server_reachable().await {
                                    let _ = reconnect_signal.send(true);
                                    consecutive_failures.store(0, std::sync::atomic::Ordering::Relaxed);
                                }
                        }
                    }
                    Err(_) => {
                        let failures = consecutive_failures.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                        tracing::debug!(server = ssh_client.server_name(), "SSH channel health check timed out, failures={}", failures);
                        
                        if failures >= settings.consecutive_failure_threshold
                            && ssh_client.verify_server_reachable().await {
                                let _ = reconnect_signal.send(true);
                                consecutive_failures.store(0, std::sync::atomic::Ordering::Relaxed);
                            }
                    }
                }
            }
        })
    }

    pub fn stop_check_loop(&self) {
        self.cancel_token.cancel();
    }

    pub fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn reset_failures(&self) {
        self.consecutive_failures.store(0, std::sync::atomic::Ordering::Relaxed);
    }
}
