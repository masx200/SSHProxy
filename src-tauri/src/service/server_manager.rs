use std::sync::Arc;
use tokio::sync::Mutex;

use crate::crypto::CryptoService;
use crate::db::repository::{AppSettings, DbRepository, ServerConfig};
use crate::error::{AppError, AppResult};
use crate::ssh::client::SshClient;

/// Server management service that combines database operations with crypto.
pub struct ServerManager {
    db: Arc<Mutex<DbRepository>>,
    crypto: CryptoService,
}

impl ServerManager {
    /// Create a new ServerManager.
    pub fn new(db: Arc<Mutex<DbRepository>>, crypto: CryptoService) -> Self {
        Self { db, crypto }
    }

    /// Create a new server configuration.
    pub async fn create_server(&self, config: &CreateServerInput) -> AppResult<ServerConfig> {
        let password_encrypted = match &config.password {
            Some(p) => Some(self.crypto.encrypt(p)?),
            None => None,
        };
        let private_key_encrypted = match &config.private_key {
            Some(k) => Some(self.crypto.encrypt(k)?),
            None => None,
        };
        let passphrase_encrypted = match &config.private_key_passphrase {
            Some(p) => Some(self.crypto.encrypt(p)?),
            None => None,
        };

        let db = self.db.lock().await;
        let id = db.insert_server(
            &config.name,
            &config.host,
            config.port,
            &config.username,
            password_encrypted.as_deref(),
            private_key_encrypted.as_deref(),
            passphrase_encrypted.as_deref(),
            &config.auth_type,
            config.socks5_port,
            config.http_port,
            config.group_order.unwrap_or(0),
            config.group_name.as_deref(),
        )?;
        drop(db);

        self.get_server(id).await
    }

    /// Update an existing server configuration.
    pub async fn update_server(&self, id: u64, config: &UpdateServerInput) -> AppResult<ServerConfig> {
        let existing = {
            let db = self.db.lock().await;
            db.get_server_by_id(id)?
                .ok_or(AppError::NotFound(id))?
        };

        let name = config.name.as_deref().unwrap_or(&existing.name);
        let host = config.host.as_deref().unwrap_or(&existing.host);
        let port = config.port.unwrap_or(existing.port);
        let username = config.username.as_deref().unwrap_or(&existing.username);
        let auth_type = config.auth_type.as_ref().unwrap_or(&existing.auth_type);
        let socks5_port = config.socks5_port.unwrap_or(existing.socks5_port);
        let http_port = config.http_port.unwrap_or(existing.http_port);
        let group_order = config.group_order.unwrap_or(existing.group_order);
        let group_name = config.group_name.as_deref().or(existing.group_name.as_deref());

        let password_encrypted = match &config.password {
            Some(p) => Some(self.crypto.encrypt(p)?),
            None => existing.password_encrypted.clone(),
        };
        let private_key_encrypted = match &config.private_key {
            Some(k) => Some(self.crypto.encrypt(k)?),
            None => existing.private_key_encrypted.clone(),
        };
        let passphrase_encrypted = match &config.private_key_passphrase {
            Some(p) => Some(self.crypto.encrypt(p)?),
            None => existing.private_key_passphrase_encrypted.clone(),
        };

        let db = self.db.lock().await;
        db.update_server(
            id,
            name,
            host,
            port,
            username,
            password_encrypted.as_deref(),
            private_key_encrypted.as_deref(),
            passphrase_encrypted.as_deref(),
            auth_type,
            socks5_port,
            http_port,
            group_order,
            group_name,
        )?;
        drop(db);

        self.get_server(id).await
    }

    /// Delete a server by ID.
    pub async fn delete_server(&self, id: u64) -> AppResult<()> {
        let db = self.db.lock().await;
        db.delete_server(id)
    }

    /// List all servers.
    pub async fn list_servers(&self) -> AppResult<Vec<ServerConfig>> {
        let db = self.db.lock().await;
        db.get_all_servers()
    }

    /// Get a single server by ID.
    pub async fn get_server(&self, id: u64) -> AppResult<ServerConfig> {
        let db = self.db.lock().await;
        db.get_server_by_id(id)?
            .ok_or(AppError::NotFound(id))
    }

    /// Get application settings.
    pub async fn get_settings(&self) -> AppResult<AppSettings> {
        let db = self.db.lock().await;
        db.get_settings()
    }

    /// Save application settings.
    pub async fn save_settings(&self, settings: &AppSettings) -> AppResult<()> {
        let db = self.db.lock().await;
        db.save_settings(settings)
    }

    /// Decrypt server credentials and create an SshClient.
    pub fn create_ssh_client(&self, config: &ServerConfig) -> AppResult<SshClient> {
        let password = match &config.password_encrypted {
            Some(enc) => Some(self.crypto.decrypt(enc)?),
            None => None,
        };
        let private_key = match &config.private_key_encrypted {
            Some(enc) => Some(self.crypto.decrypt(enc)?),
            None => None,
        };
        let passphrase = match &config.private_key_passphrase_encrypted {
            Some(enc) => Some(self.crypto.decrypt(enc)?),
            None => None,
        };

        Ok(SshClient::new(config.clone(), password, private_key, passphrase))
    }

    /// Test connectivity to a server by checking DNS, TCP, SSH, and command execution.
    pub async fn test_connectivity(&self, id: u64) -> AppResult<ConnectivityResult> {
        let config = self.get_server(id).await?;
        let start = std::time::Instant::now();

        // Step 1: DNS resolution
        let dns_ok = tokio::net::lookup_host(format!("{}:{}", config.host, config.port))
            .await
            .is_ok();

        if !dns_ok {
            return Ok(ConnectivityResult {
                dns_ok: false,
                tcp_ok: false,
                ssh_ok: false,
                command_ok: false,
                error_message: Some("DNS resolution failed".to_string()),
                total_time_ms: start.elapsed().as_millis() as u64,
            });
        }

        // Step 2: TCP connection
        let tcp_result = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            tokio::net::TcpStream::connect(format!("{}:{}", config.host, config.port)),
        )
        .await;

        let tcp_ok = tcp_result.is_ok() && tcp_result.unwrap().is_ok();

        if !tcp_ok {
            return Ok(ConnectivityResult {
                dns_ok: true,
                tcp_ok: false,
                ssh_ok: false,
                command_ok: false,
                error_message: Some("TCP connection failed".to_string()),
                total_time_ms: start.elapsed().as_millis() as u64,
            });
        }

        // Step 3: SSH connection
        let ssh_client = self.create_ssh_client(&config)?;
        let ssh_ok = ssh_client.connect().await.is_ok();

        if !ssh_ok {
            return Ok(ConnectivityResult {
                dns_ok: true,
                tcp_ok: true,
                ssh_ok: false,
                command_ok: false,
                error_message: Some("SSH connection/authentication failed".to_string()),
                total_time_ms: start.elapsed().as_millis() as u64,
            });
        }

        // Step 4: Execute a command
        let command_ok = ssh_client.open_channel("127.0.0.1", 22).await.is_ok();

        let _ = ssh_client.disconnect().await;

        Ok(ConnectivityResult {
            dns_ok: true,
            tcp_ok: true,
            ssh_ok: true,
            command_ok,
            error_message: None,
            total_time_ms: start.elapsed().as_millis() as u64,
        })
    }
}

/// Input for creating a new server.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct CreateServerInput {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: Option<String>,
    pub private_key: Option<String>,
    pub private_key_passphrase: Option<String>,
    pub auth_type: crate::db::repository::AuthType,
    pub socks5_port: u16,
    pub http_port: u16,
    pub group_order: Option<i32>,
    pub group_name: Option<String>,
}

/// Input for updating an existing server. All fields optional (partial update).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct UpdateServerInput {
    pub name: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub private_key: Option<String>,
    pub private_key_passphrase: Option<String>,
    pub auth_type: Option<crate::db::repository::AuthType>,
    pub socks5_port: Option<u16>,
    pub http_port: Option<u16>,
    pub group_order: Option<i32>,
    pub group_name: Option<String>,
}

/// Result of a connectivity test.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ConnectivityResult {
    pub dns_ok: bool,
    pub tcp_ok: bool,
    pub ssh_ok: bool,
    pub command_ok: bool,
    pub error_message: Option<String>,
    pub total_time_ms: u64,
}
