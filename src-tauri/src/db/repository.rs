use rusqlite::{params, Connection, Result as SqliteResult};
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::error::{AppError, AppResult};
use crate::db::migration;

/// Authentication type for SSH connections.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub enum AuthType {
    Password,
    PrivateKey,
}

impl AuthType {
    pub fn as_str(&self) -> &str {
        match self {
            AuthType::Password => "Password",
            AuthType::PrivateKey => "PrivateKey",
        }
    }

    pub fn from_str(s: &str) -> AppResult<Self> {
        match s {
            "Password" => Ok(AuthType::Password),
            "PrivateKey" => Ok(AuthType::PrivateKey),
            _ => Err(AppError::InvalidConfig(format!(
                "Invalid auth type: {}",
                s
            ))),
        }
    }
}

/// Server configuration stored in the database.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub id: u64,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password_encrypted: Option<String>,
    pub private_key_encrypted: Option<String>,
    pub private_key_passphrase_encrypted: Option<String>,
    pub auth_type: AuthType,
    pub socks5_port: u16,
    pub http_port: u16,
    pub group_order: i32,
    pub group_name: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Database row representation for a server.
#[derive(Debug, Clone)]
struct ServerRow {
    id: i64,
    name: String,
    host: String,
    port: i64,
    username: String,
    password_encrypted: Option<String>,
    private_key_encrypted: Option<String>,
    private_key_passphrase_encrypted: Option<String>,
    auth_type: String,
    socks5_port: i64,
    http_port: i64,
    group_order: i32,
    group_name: Option<String>,
    created_at: String,
    updated_at: String,
}

impl From<ServerRow> for ServerConfig {
    fn from(row: ServerRow) -> Self {
        Self {
            id: row.id as u64,
            name: row.name,
            host: row.host,
            port: row.port as u16,
            username: row.username,
            password_encrypted: row.password_encrypted,
            private_key_encrypted: row.private_key_encrypted,
            private_key_passphrase_encrypted: row.private_key_passphrase_encrypted,
            auth_type: AuthType::from_str(&row.auth_type).unwrap_or(AuthType::Password),
            socks5_port: row.socks5_port as u16,
            http_port: row.http_port as u16,
            group_order: row.group_order,
            group_name: row.group_name,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

/// Application settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub default_socks5_port: u16,
    pub default_http_port: u16,
    pub auto_reconnect_enabled: bool,
    pub health_check_interval_secs: u32,
    pub consecutive_failure_threshold: u32,
    pub reconnect_max_backoff_secs: u32,
    pub active_traffic_exempt: bool,
    pub failover_enabled: bool,
    pub failover_threshold: u32,
    pub log_level: String,
    pub auto_start: bool,
    pub minimize_to_tray: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            default_socks5_port: 10800,
            default_http_port: 8080,
            auto_reconnect_enabled: true,
            health_check_interval_secs: 30,
            consecutive_failure_threshold: 3,
            reconnect_max_backoff_secs: 60,
            active_traffic_exempt: true,
            failover_enabled: true,
            failover_threshold: 3,
            log_level: "Info".to_string(),
            auto_start: false,
            minimize_to_tray: true,
        }
    }
}

/// Database repository for CRUD operations.
pub struct DbRepository {
    conn: Connection,
}

impl DbRepository {
    /// Create a new database connection and run migrations.
    pub fn new(path: &Path) -> AppResult<Self> {
        let conn = Connection::open(path).map_err(AppError::Database)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .map_err(AppError::Database)?;
        migration::run_migrations(&conn)?;
        migration::init_default_settings(&conn)?;
        Ok(Self { conn })
    }

    /// Insert a new server and return its ID.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_server(
        &self,
        name: &str,
        host: &str,
        port: u16,
        username: &str,
        password_encrypted: Option<&str>,
        private_key_encrypted: Option<&str>,
        private_key_passphrase_encrypted: Option<&str>,
        auth_type: &AuthType,
        socks5_port: u16,
        http_port: u16,
        group_order: i32,
        group_name: Option<&str>,
    ) -> AppResult<u64> {
        self.conn.execute(
            "INSERT INTO servers (name, host, port, username, password_encrypted, private_key_encrypted, private_key_passphrase_encrypted, auth_type, socks5_port, http_port, group_order, group_name)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                name, host, port, username, password_encrypted,
                private_key_encrypted, private_key_passphrase_encrypted,
                auth_type.as_str(), socks5_port, http_port, group_order, group_name
            ],
        ).map_err(AppError::Database)?;
        Ok(self.conn.last_insert_rowid() as u64)
    }

    /// Update an existing server configuration.
    #[allow(clippy::too_many_arguments)]
    pub fn update_server(
        &self,
        id: u64,
        name: &str,
        host: &str,
        port: u16,
        username: &str,
        password_encrypted: Option<&str>,
        private_key_encrypted: Option<&str>,
        private_key_passphrase_encrypted: Option<&str>,
        auth_type: &AuthType,
        socks5_port: u16,
        http_port: u16,
        group_order: i32,
        group_name: Option<&str>,
    ) -> AppResult<()> {
        let rows_affected = self.conn.execute(
            "UPDATE servers SET name=?1, host=?2, port=?3, username=?4, password_encrypted=?5,
             private_key_encrypted=?6, private_key_passphrase_encrypted=?7, auth_type=?8,
             socks5_port=?9, http_port=?10, group_order=?11, group_name=?12,
             updated_at=datetime('now')
             WHERE id=?13",
            params![
                name, host, port, username, password_encrypted,
                private_key_encrypted, private_key_passphrase_encrypted,
                auth_type.as_str(), socks5_port, http_port, group_order, group_name, id as i64
            ],
        ).map_err(AppError::Database)?;

        if rows_affected == 0 {
            return Err(AppError::NotFound(id));
        }
        Ok(())
    }

    /// Delete a server by ID.
    pub fn delete_server(&self, id: u64) -> AppResult<()> {
        let rows_affected = self
            .conn
            .execute("DELETE FROM servers WHERE id=?1", params![id as i64])
            .map_err(AppError::Database)?;

        if rows_affected == 0 {
            return Err(AppError::NotFound(id));
        }
        Ok(())
    }

    /// Get all servers ordered by group_order.
    pub fn get_all_servers(&self) -> AppResult<Vec<ServerConfig>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, host, port, username, password_encrypted, private_key_encrypted,
                 private_key_passphrase_encrypted, auth_type, socks5_port, http_port, group_order,
                 group_name, created_at, updated_at FROM servers ORDER BY group_order ASC"
            )
            .map_err(AppError::Database)?;

        let rows = stmt
            .query_map([], |row| {
                Ok(ServerRow {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    host: row.get(2)?,
                    port: row.get(3)?,
                    username: row.get(4)?,
                    password_encrypted: row.get(5)?,
                    private_key_encrypted: row.get(6)?,
                    private_key_passphrase_encrypted: row.get(7)?,
                    auth_type: row.get(8)?,
                    socks5_port: row.get(9)?,
                    http_port: row.get(10)?,
                    group_order: row.get(11)?,
                    group_name: row.get(12)?,
                    created_at: row.get(13)?,
                    updated_at: row.get(14)?,
                })
            })
            .map_err(AppError::Database)?;

        let servers: Vec<ServerConfig> = rows
            .filter_map(|r| r.ok())
            .map(|r| r.into())
            .collect();

        Ok(servers)
    }

    /// Get a single server by ID.
    pub fn get_server_by_id(&self, id: u64) -> AppResult<Option<ServerConfig>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, host, port, username, password_encrypted, private_key_encrypted,
                 private_key_passphrase_encrypted, auth_type, socks5_port, http_port, group_order,
                 group_name, created_at, updated_at FROM servers WHERE id=?1"
            )
            .map_err(AppError::Database)?;

        let result = stmt
            .query_row(params![id as i64], |row| {
                Ok(ServerRow {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    host: row.get(2)?,
                    port: row.get(3)?,
                    username: row.get(4)?,
                    password_encrypted: row.get(5)?,
                    private_key_encrypted: row.get(6)?,
                    private_key_passphrase_encrypted: row.get(7)?,
                    auth_type: row.get(8)?,
                    socks5_port: row.get(9)?,
                    http_port: row.get(10)?,
                    group_order: row.get(11)?,
                    group_name: row.get(12)?,
                    created_at: row.get(13)?,
                    updated_at: row.get(14)?,
                })
            });

        match result {
            Ok(row) => Ok(Some(row.into())),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(AppError::Database(e)),
        }
    }

    /// Get application settings.
    pub fn get_settings(&self) -> AppResult<AppSettings> {
        let mut settings = AppSettings::default();

        let keys = [
            "default_socks5_port",
            "default_http_port",
            "auto_reconnect_enabled",
            "health_check_interval_secs",
            "consecutive_failure_threshold",
            "reconnect_max_backoff_secs",
            "active_traffic_exempt",
            "failover_enabled",
            "failover_threshold",
            "log_level",
            "auto_start",
            "minimize_to_tray",
        ];

        for key in &keys {
            let result: SqliteResult<String> = self
                .conn
                .query_row(
                    "SELECT value FROM settings WHERE key=?1",
                    params![key],
                    |row| row.get(0),
                );

            if let Ok(value) = result {
                match *key {
                    "default_socks5_port" => settings.default_socks5_port = value.parse().unwrap_or(10800),
                    "default_http_port" => settings.default_http_port = value.parse().unwrap_or(8080),
                    "auto_reconnect_enabled" => settings.auto_reconnect_enabled = value.parse().unwrap_or(true),
                    "health_check_interval_secs" => settings.health_check_interval_secs = value.parse().unwrap_or(30),
                    "consecutive_failure_threshold" => settings.consecutive_failure_threshold = value.parse().unwrap_or(3),
                    "reconnect_max_backoff_secs" => settings.reconnect_max_backoff_secs = value.parse().unwrap_or(60),
                    "active_traffic_exempt" => settings.active_traffic_exempt = value.parse().unwrap_or(true),
                    "failover_enabled" => settings.failover_enabled = value.parse().unwrap_or(true),
                    "failover_threshold" => settings.failover_threshold = value.parse().unwrap_or(3),
                    "log_level" => settings.log_level = value,
                    "auto_start" => settings.auto_start = value.parse().unwrap_or(false),
                    "minimize_to_tray" => settings.minimize_to_tray = value.parse().unwrap_or(true),
                    _ => {}
                }
            }
        }

        Ok(settings)
    }

    /// Save application settings.
    pub fn save_settings(&self, settings: &AppSettings) -> AppResult<()> {
        let pairs = [
            ("default_socks5_port", settings.default_socks5_port.to_string()),
            ("default_http_port", settings.default_http_port.to_string()),
            ("auto_reconnect_enabled", settings.auto_reconnect_enabled.to_string()),
            ("health_check_interval_secs", settings.health_check_interval_secs.to_string()),
            ("consecutive_failure_threshold", settings.consecutive_failure_threshold.to_string()),
            ("reconnect_max_backoff_secs", settings.reconnect_max_backoff_secs.to_string()),
            ("active_traffic_exempt", settings.active_traffic_exempt.to_string()),
            ("failover_enabled", settings.failover_enabled.to_string()),
            ("failover_threshold", settings.failover_threshold.to_string()),
            ("log_level", settings.log_level.clone()),
            ("auto_start", settings.auto_start.to_string()),
            ("minimize_to_tray", settings.minimize_to_tray.to_string()),
        ];

        for (key, value) in &pairs {
            self.conn
                .execute(
                    "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
                    params![key, value],
                )
                .map_err(AppError::Database)?;
        }

        Ok(())
    }
}
