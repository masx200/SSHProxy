use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::Emitter;
use tokio::net::TcpListener;
use tokio::sync::{watch, Mutex};

use crate::db::repository::AppSettings;
use crate::error::{AppError, AppResult};
use crate::proxy::http::handle_http_connect;
use crate::proxy::socks5::handle_socks5_connection;
use crate::service::traffic_stats::{TrafficCounter, TrafficSnapshot};
use crate::ssh::client::SshClient;
use crate::ssh::tunnel::{forward_connection, TunnelConfig};
use crate::worker::health_checker::HealthChecker;

/// State of a proxy worker.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum ProxyWorkerState {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
}

/// Proxy worker that manages a single server's SSH connection and proxy listeners.
pub struct ProxyWorker {
    server_id: u64,
    server_name: String,
    ssh_client: Arc<SshClient>,
    socks5_port: u16,
    http_port: u16,
    traffic_counter: Arc<TrafficCounter>,
    health_checker: Arc<HealthChecker>,
    state: Arc<parking_lot::Mutex<ProxyWorkerState>>,
    cancel_token: Arc<tokio_util::sync::CancellationToken>,
    socks5_listener: Arc<Mutex<Option<TcpListener>>>,
    http_listener: Arc<Mutex<Option<TcpListener>>>,
    app_handle: tauri::AppHandle,
    settings: AppSettings,
    reconnect_backoff: Arc<parking_lot::Mutex<u32>>,
}

impl ProxyWorker {
    /// Create a new ProxyWorker.
    pub fn new(
        ssh_client: SshClient,
        settings: AppSettings,
        app_handle: tauri::AppHandle,
    ) -> Self {
        let config = ssh_client.config();
        let server_id = config.id;
        let server_name = config.name.clone();
        let socks5_port = config.socks5_port;
        let http_port = config.http_port;

        let ssh_client_arc = Arc::new(ssh_client);
        let traffic_counter = Arc::new(TrafficCounter::new());
        let health_checker = Arc::new(HealthChecker::new(
            ssh_client_arc.clone(),
            traffic_counter.clone(),
            settings.clone(),
        ));

        Self {
            server_id,
            server_name,
            ssh_client: ssh_client_arc,
            socks5_port,
            http_port,
            traffic_counter,
            health_checker,
            state: Arc::new(parking_lot::Mutex::new(ProxyWorkerState::Disconnected)),
            cancel_token: Arc::new(tokio_util::sync::CancellationToken::new()),
            socks5_listener: Arc::new(Mutex::new(None)),
            http_listener: Arc::new(Mutex::new(None)),
            app_handle,
            settings,
            reconnect_backoff: Arc::new(parking_lot::Mutex::new(0)),
        }
    }

    /// Start the proxy worker: connect SSH, bind listeners, start health checks.
    pub async fn start(&self) -> AppResult<()> {
        self.set_state(ProxyWorkerState::Connecting);

        // Connect SSH
        match self.ssh_client.connect().await {
            Ok(()) => {
                tracing::info!(
                    server = %self.server_name,
                    socks5_port = self.socks5_port,
                    http_port = self.http_port,
                    "SSH connected, starting proxy listeners"
                );
            }
            Err(e) => {
                self.set_state(ProxyWorkerState::Disconnected);
                tracing::error!(server = %self.server_name, error = %e, "SSH connection failed");
                return Err(e);
            }
        }

        // Bind SOCKS5 listener
        let socks5_addr = format!("127.0.0.1:{}", self.socks5_port);
        let socks5_listener = match TcpListener::bind(&socks5_addr).await {
            Ok(l) => l,
            Err(_) => {
                self.ssh_client.disconnect().await.ok();
                self.set_state(ProxyWorkerState::Disconnected);
                return Err(AppError::PortInUse(self.socks5_port));
            }
        };
        *self.socks5_listener.lock().await = Some(socks5_listener);

        // Bind HTTP CONNECT listener
        let http_addr = format!("127.0.0.1:{}", self.http_port);
        let http_listener = match TcpListener::bind(&http_addr).await {
            Ok(l) => l,
            Err(_) => {
                *self.socks5_listener.lock().await = None;
                self.ssh_client.disconnect().await.ok();
                self.set_state(ProxyWorkerState::Disconnected);
                return Err(AppError::PortInUse(self.http_port));
            }
        };
        *self.http_listener.lock().await = Some(http_listener);

        self.set_state(ProxyWorkerState::Connected);

        // Start SOCKS5 accept loop
        self.start_socks5_loop().await;

        // Start HTTP CONNECT accept loop
        self.start_http_loop().await;

        // Start health check loop with reconnect signal
        self.start_health_check().await;

        // Start traffic emission loop
        self.start_traffic_emit().await;

        Ok(())
    }

    /// Stop the proxy worker: disconnect SSH, close listeners, stop health checks.
    pub async fn stop(&self) -> AppResult<()> {
        tracing::info!(server = %self.server_name, "Stopping proxy worker");

        // Cancel all tasks — accept loops will break on next select! iteration
        self.cancel_token.cancel();

        // Stop health checker
        self.health_checker.stop_check_loop();

        // Close listeners with timeout (accept loops hold these locks briefly)
        {
            let socks5_guard = tokio::time::timeout(
                Duration::from_secs(2),
                self.socks5_listener.lock(),
            ).await;
            if let Ok(mut guard) = socks5_guard {
                *guard = None;
            } else {
                tracing::warn!(server = %self.server_name, "Timed out waiting for socks5 listener lock");
            }
        }
        {
            let http_guard = tokio::time::timeout(
                Duration::from_secs(2),
                self.http_listener.lock(),
            ).await;
            if let Ok(mut guard) = http_guard {
                *guard = None;
            } else {
                tracing::warn!(server = %self.server_name, "Timed out waiting for http listener lock");
            }
        }

        // Disconnect SSH (with timeout to avoid hanging)
        let _ = tokio::time::timeout(
            Duration::from_secs(3),
            self.ssh_client.disconnect(),
        ).await;

        self.set_state(ProxyWorkerState::Disconnected);
        tracing::info!(server = %self.server_name, "Proxy worker stopped");
        Ok(())
    }

    /// Get the current worker state.
    pub fn get_state(&self) -> ProxyWorkerState {
        *self.state.lock()
    }

    /// Get a traffic snapshot.
    pub fn get_traffic(&self) -> TrafficSnapshot {
        self.traffic_counter.snapshot()
    }

    /// Get the server ID.
    pub fn server_id(&self) -> u64 {
        self.server_id
    }

    /// Attempt to reconnect with exponential backoff.
    /// v3 reconnection strategy:
    /// 1. Close old SSH connection
    /// 2. Close listening ports
    /// 3. Wait for ports to be released
    /// 4. Establish new SSH connection
    /// 5. Re-bind listening ports
    pub async fn reconnect(&self) -> AppResult<()> {
        self.set_state(ProxyWorkerState::Reconnecting);

        let backoff_secs = {
            let backoff = self.reconnect_backoff.lock();
            let secs = 2u64.pow(*backoff);
            let max_secs = self.settings.reconnect_max_backoff_secs as u64;
            secs.min(max_secs)
        };

        tracing::info!(
            server = %self.server_name,
            backoff_secs = backoff_secs,
            "Starting reconnection with backoff"
        );

        tokio::time::sleep(Duration::from_secs(backoff_secs)).await;

        // Increment backoff for next attempt
        {
            let mut backoff = self.reconnect_backoff.lock();
            *backoff = backoff.saturating_add(1);
        }

        // Step 1: Close old SSH connection
        tracing::debug!(server = %self.server_name, "Closing old SSH connection");
        self.ssh_client.disconnect().await.ok();

        // Step 2: Close listening ports
        tracing::debug!(server = %self.server_name, "Closing listening ports");
        *self.socks5_listener.lock().await = None;
        *self.http_listener.lock().await = None;

        // Step 3: Wait for ports to be released (poll, max 2s)
        let max_wait = Duration::from_secs(2);
        let start = std::time::Instant::now();
        while start.elapsed() < max_wait {
            let socks5_addr = format!("127.0.0.1:{}", self.socks5_port);
            if tokio::net::TcpListener::bind(&socks5_addr).await.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        // Step 4: Establish new SSH connection
        tracing::debug!(server = %self.server_name, "Establishing new SSH connection");
        if let Err(e) = self.ssh_client.connect().await {
            tracing::error!(server = %self.server_name, error = %e, "Reconnection failed");
            self.set_state(ProxyWorkerState::Disconnected);
            return Err(e);
        }

        // Step 5: Re-bind listening ports
        let socks5_addr = format!("127.0.0.1:{}", self.socks5_port);
        let socks5_listener = TcpListener::bind(&socks5_addr).await.map_err(|_| {
            AppError::PortInUse(self.socks5_port)
        })?;
        *self.socks5_listener.lock().await = Some(socks5_listener);

        let http_addr = format!("127.0.0.1:{}", self.http_port);
        let http_listener = TcpListener::bind(&http_addr).await.map_err(|_| {
            AppError::PortInUse(self.http_port)
        })?;
        *self.http_listener.lock().await = Some(http_listener);

        // Reset traffic counter session
        self.traffic_counter.reset_session();

        // Reset backoff on successful reconnect
        {
            let mut backoff = self.reconnect_backoff.lock();
            *backoff = 0;
        }

        // Restart accept loops and health check
        self.start_socks5_loop().await;
        self.start_http_loop().await;
        self.start_health_check().await;

        self.set_state(ProxyWorkerState::Connected);
        tracing::info!(server = %self.server_name, "Reconnection successful");

        Ok(())
    }

    /// Start the SOCKS5 accept loop.
    async fn start_socks5_loop(&self) {
        let ssh_client = self.ssh_client.clone();
        let traffic_counter = self.traffic_counter.clone();
        let cancel_token = self.cancel_token.clone();
        let server_name = self.server_name.clone();
        let listener_arc = self.socks5_listener.clone();

        tokio::spawn(async move {
            loop {
                let listener_opt = listener_arc.lock().await;
                let listener = match listener_opt.as_ref() {
                    Some(l) => l,
                    None => break,
                };

                let accept_result = tokio::select! {
                    result = listener.accept() => result,
                    _ = cancel_token.cancelled() => break,
                };

                // Release lock before processing
                drop(listener_opt);

                match accept_result {
                    Ok((stream, addr)) => {
                        tracing::debug!(
                            server = %server_name,
                            client_addr = %addr,
                            "New SOCKS5 connection"
                        );

                        let ssh_client = ssh_client.clone();
                        let traffic_counter = traffic_counter.clone();

                        tokio::spawn(async move {
                            let mut stream = stream;
                            match handle_socks5_connection(&mut stream).await {
                                Ok(request) => {
                                    let tunnel_config = TunnelConfig {
                                        target_host: request.target_host,
                                        target_port: request.target_port,
                                    };
                                    if let Err(e) = forward_connection(
                                        &ssh_client,
                                        stream,
                                        &tunnel_config,
                                        &traffic_counter,
                                    )
                                    .await
                                    {
                                        tracing::debug!(
                                            target = %tunnel_config.target_host,
                                            error = %e,
                                            "SOCKS5 tunnel forwarding failed"
                                        );
                                    }
                                }
                                Err(e) => {
                                    tracing::debug!(
                                        error = %e,
                                        "SOCKS5 handshake failed"
                                    );
                                }
                            }
                        });
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "SOCKS5 accept error");
                        break;
                    }
                }
            }
        });
    }

    /// Start the HTTP CONNECT accept loop.
    async fn start_http_loop(&self) {
        let ssh_client = self.ssh_client.clone();
        let traffic_counter = self.traffic_counter.clone();
        let cancel_token = self.cancel_token.clone();
        let server_name = self.server_name.clone();
        let listener_arc = self.http_listener.clone();

        tokio::spawn(async move {
            loop {
                let listener_opt = listener_arc.lock().await;
                let listener = match listener_opt.as_ref() {
                    Some(l) => l,
                    None => break,
                };

                let accept_result = tokio::select! {
                    result = listener.accept() => result,
                    _ = cancel_token.cancelled() => break,
                };

                drop(listener_opt);

                match accept_result {
                    Ok((stream, addr)) => {
                        tracing::debug!(
                            server = %server_name,
                            client_addr = %addr,
                            "New HTTP CONNECT connection"
                        );

                        let ssh_client = ssh_client.clone();
                        let traffic_counter = traffic_counter.clone();

                        tokio::spawn(async move {
                            let mut stream = stream;
                            match handle_http_connect(&mut stream).await {
                                Ok(request) => {
                                    let tunnel_config = TunnelConfig {
                                        target_host: request.target_host,
                                        target_port: request.target_port,
                                    };
                                    if let Err(e) = forward_connection(
                                        &ssh_client,
                                        stream,
                                        &tunnel_config,
                                        &traffic_counter,
                                    )
                                    .await
                                    {
                                        tracing::debug!(
                                            target = %tunnel_config.target_host,
                                            error = %e,
                                            "HTTP CONNECT tunnel forwarding failed"
                                        );
                                    }
                                }
                                Err(e) => {
                                    tracing::debug!(
                                        error = %e,
                                        "HTTP CONNECT handshake failed"
                                    );
                                }
                            }
                        });
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "HTTP CONNECT accept error");
                        break;
                    }
                }
            }
        });
    }

    /// Start the health check loop with a reconnect signal.
    async fn start_health_check(&self) {
        let (reconnect_tx, mut reconnect_rx) = watch::channel(false);
        let _handle = self.health_checker.start_check_loop(reconnect_tx);

        let cancel_token = self.cancel_token.clone();
        let server_name = self.server_name.clone();
        let server_id = self.server_id;
        let app_handle = self.app_handle.clone();

        // Monitor reconnect signal
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = cancel_token.cancelled() => break,
                    _ = reconnect_rx.changed() => {
                        if *reconnect_rx.borrow() {
                            tracing::info!(
                                server = %server_name,
                                "Reconnect signal received from health checker"
                            );
                            // Emit reconnect event so ProxyManager can handle it
                            let payload = serde_json::json!({
                                "server_id": server_id,
                                "state": "Reconnecting",
                            });
                            let _ = app_handle.emit("proxy:state_changed", &payload);
                        }
                    }
                }
            }
        });
    }

    /// Start the traffic statistics emission loop.
    async fn start_traffic_emit(&self) {
        let app_handle = self.app_handle.clone();
        let traffic_counter = self.traffic_counter.clone();
        let server_id = self.server_id;
        let cancel_token = self.cancel_token.clone();

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(1));
            loop {
                tokio::select! {
                    _ = interval.tick() => {}
                    _ = cancel_token.cancelled() => break,
                }

                let snapshot = traffic_counter.snapshot();
                let payload = serde_json::json!({
                    "server_id": server_id,
                    "snapshot": snapshot,
                });
                let _ = app_handle.emit("proxy:traffic", &payload);
            }
        });
    }

    /// Set the worker state and emit an event.
    fn set_state(&self, new_state: ProxyWorkerState) {
        let old_state = {
            let mut state = self.state.lock();
            let old = *state;
            *state = new_state;
            old
        };

        if old_state != new_state {
            tracing::info!(
                server = %self.server_name,
                from = ?old_state,
                to = ?new_state,
                "Proxy state changed"
            );

            let payload = serde_json::json!({
                "server_id": self.server_id,
                "state": new_state,
            });
            let _ = self.app_handle.emit("proxy:state_changed", &payload);
        }
    }
}
