use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex as TokioMutex;

use russh::client;
use russh::kex;

use crate::db::repository::{AuthType, ServerConfig};
use crate::error::{AppError, AppResult};

/// SSH client handler for russh connection callbacks.
struct ClientHandler;

#[async_trait::async_trait]
#[async_trait::async_trait]
impl client::Handler for ClientHandler {
    type Error = AppError;

    async fn check_server_key(
        &mut self,
        _server_public_key: &ssh_key::PublicKey,
    ) -> Result<bool, Self::Error> {
        // Accept all server keys (TODO: implement key verification / known_hosts)
        Ok(true)
    }
}

/// SSH client that wraps russh for connecting to SSH servers
/// and opening direct-tcpip channels for proxy forwarding.
pub struct SshClient {
    config: ServerConfig,
    session: Arc<TokioMutex<Option<client::Handle<ClientHandler>>>>,
    decrypted_password: Option<String>,
    decrypted_key: Option<String>,
    decrypted_passphrase: Option<String>,
}

impl SshClient {
    /// Create a new SshClient from a server configuration and decrypted credentials.
    pub fn new(
        config: ServerConfig,
        password: Option<String>,
        private_key: Option<String>,
        passphrase: Option<String>,
    ) -> Self {
        Self {
            config,
            session: Arc::new(TokioMutex::new(None)),
            decrypted_password: password,
            decrypted_key: private_key,
            decrypted_passphrase: passphrase,
        }
    }

    /// Connect to the SSH server.
    pub async fn connect(&self) -> AppResult<()> {
        let mut session_guard = self.session.lock().await;

        // Close existing connection if any
        if session_guard.is_some() {
            self.disconnect_internal(&mut session_guard).await?;
        }

        // Build KEX algorithm list:
        // - Start with safe modern algorithms
        // - Append older DH groups (group14-sha1, group1-sha1) for VPS compatibility
        let kex_list: Vec<kex::Name> = vec![
            kex::CURVE25519,
            kex::CURVE25519_PRE_RFC_8731,
            kex::DH_G16_SHA512,
            kex::DH_G14_SHA256,
            kex::EXTENSION_SUPPORT_AS_CLIENT,
            kex::EXTENSION_SUPPORT_AS_SERVER,
            kex::EXTENSION_OPENSSH_STRICT_KEX_AS_CLIENT,
            kex::EXTENSION_OPENSSH_STRICT_KEX_AS_SERVER,
            // Older DH groups for VPS compatibility (some VPS only support these)
            kex::DH_G14_SHA1,
            kex::DH_G1_SHA1,
        ];

        let preferred = russh::Preferred {
            kex: std::borrow::Cow::Owned(kex_list),
            ..russh::Preferred::DEFAULT
        };

        let config = Arc::new(client::Config {
            // 2MB window for high-throughput proxy forwarding
            window_size: 2_097_152,
            // 64KB max packet size (default 32KB is too small for SOCKS5)
            maximum_packet_size: 65_536,
            // Send SSH keepalive every 15s to prevent VPS from dropping idle connections
            keepalive_interval: Some(Duration::from_secs(15)),
            // Close connection after 5min of inactivity
            inactivity_timeout: Some(Duration::from_secs(300)),
            // Max unresponsive keepalives before disconnect (default 3 is fine)
            keepalive_max: 3,
            // Apply extended algorithm preferences
            preferred,
            ..Default::default()
        });

        let handler = ClientHandler;
        let mut session = client::connect(config, (self.config.host.as_str(), self.config.port), handler)
            .await
            .map_err(|e| AppError::Ssh(format!("Connection failed: {}", e)))?;

        // Authenticate based on auth type
        let auth_ok = match self.config.auth_type {
            AuthType::Password => {
                let password = self.decrypted_password
                    .as_ref()
                    .ok_or_else(|| AppError::AuthFailed("No password provided".to_string()))?;
                session.authenticate_password(&self.config.username, password).await
            }
            AuthType::PrivateKey => {
                let key_str = self.decrypted_key
                    .as_ref()
                    .ok_or_else(|| AppError::AuthFailed("No private key provided".to_string()))?;
                let key_pair = if let Some(passphrase) = self.decrypted_passphrase.as_ref() {
                    russh_keys::decode_secret_key(key_str, Some(passphrase.as_str()))
                } else {
                    russh_keys::decode_secret_key(key_str, None)
                }
                .map_err(|e| AppError::AuthFailed(format!("Invalid private key: {}", e)))?;

                let key_with_alg = russh_keys::key::PrivateKeyWithHashAlg::new(
                    Arc::new(key_pair),
                    None,
                ).map_err(|e| AppError::AuthFailed(format!("Key algorithm error: {}", e)))?;

                session.authenticate_publickey(
                    &self.config.username,
                    key_with_alg,
                ).await
            }
        };

        match auth_ok {
            Ok(true) => {
                *session_guard = Some(session);
                tracing::info!(server = %self.config.name, "SSH connected successfully");
                Ok(())
            }
            Ok(false) => Err(AppError::AuthFailed("Authentication rejected by server".to_string())),
            Err(e) => Err(AppError::Ssh(format!("Authentication failed: {}", e))),
        }
    }

    /// Disconnect from the SSH server.
    pub async fn disconnect(&self) -> AppResult<()> {
        let mut session_guard = self.session.lock().await;
        self.disconnect_internal(&mut session_guard).await
    }

    /// Internal disconnect.
    async fn disconnect_internal(
        &self,
        session_guard: &mut Option<client::Handle<ClientHandler>>,
    ) -> AppResult<()> {
        if let Some(handle) = session_guard.take() {
            let _ = handle.disconnect(russh::Disconnect::ByApplication, "", "").await;
            tracing::info!(server = %self.config.name, "SSH disconnected");
        }
        Ok(())
    }

    /// Open a direct-tcpip channel to the specified target.
    pub async fn open_channel(&self, target_host: &str, target_port: u16) -> AppResult<russh::Channel<russh::client::Msg>> {
        let session_guard = self.session.lock().await;
        let session = session_guard
            .as_ref()
            .ok_or_else(|| AppError::Ssh("Not connected".to_string()))?;

        let channel = session
            .channel_open_direct_tcpip(
                target_host,
                target_port as u32,
                "127.0.0.1",
                0u32,
            )
            .await
            .map_err(|e| AppError::Ssh(format!("Failed to open channel to {}:{}: {}", target_host, target_port, e)))?;

        Ok(channel)
    }

    /// Check if the SSH session appears alive.
    pub async fn is_alive(&self) -> bool {
        let session_guard = self.session.lock().await;
        if let Some(session) = session_guard.as_ref() {
            !session.is_closed()
        } else {
            false
        }
    }

    /// Check if connected.
    pub async fn is_connected(&self) -> bool {
        self.session.lock().await.is_some()
    }

    /// Get the server config reference.
    pub fn config(&self) -> &ServerConfig {
        &self.config
    }

    /// Get the server ID.
    pub fn server_id(&self) -> u64 {
        self.config.id
    }

    /// Get the server name.
    pub fn server_name(&self) -> &str {
        &self.config.name
    }

    /// TCP-level health check: verify the session handle is still valid.
    pub async fn check_health_tcp(&self) -> bool {
        let session_guard = self.session.lock().await;
        if let Some(session) = session_guard.as_ref() {
            !session.is_closed()
        } else {
            false
        }
    }

    /// Verify that the SSH server is reachable by attempting a new connection.
    pub async fn verify_server_reachable(&self) -> bool {
        let config = Arc::new(client::Config {
            ..Default::default()
        });
        let handler = ClientHandler;

        match client::connect(
            config,
            (self.config.host.as_str(), self.config.port),
            handler,
        )
        .await
        {
            Ok(session) => {
                let _ = session.disconnect(russh::Disconnect::ByApplication, "", "").await;
                true
            }
            Err(_) => false,
        }
    }

    /// Clone the config for creating new clients.
    pub fn clone_config(&self) -> ServerConfig {
        self.config.clone()
    }
}
