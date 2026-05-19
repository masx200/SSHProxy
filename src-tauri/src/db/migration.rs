use rusqlite::Connection;

use crate::error::{AppError, AppResult};

/// Run all pending database migrations.
pub fn run_migrations(conn: &Connection) -> AppResult<()> {
    // Create migrations tracking table
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _migrations (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );"
    ).map_err(AppError::Database)?;

    let applied: Vec<i64> = {
        let mut stmt = conn
            .prepare("SELECT id FROM _migrations")
            .map_err(AppError::Database)?;
        let rows: Vec<i64> = stmt
            .query_map([], |row| row.get(0))
            .map_err(AppError::Database)?
            .filter_map(|r| r.ok())
            .collect();
        rows
    };

    // Migration 001: Initial schema
    if !applied.contains(&1) {
        apply_migration_001(conn)?;
        conn.execute(
            "INSERT INTO _migrations (id, name) VALUES (?1, ?2)",
            rusqlite::params![1i64, "001_init"],
        )
        .map_err(AppError::Database)?;
    }

    Ok(())
}

/// Apply the initial database schema migration.
fn apply_migration_001(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS servers (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            host TEXT NOT NULL,
            port INTEGER NOT NULL DEFAULT 22,
            username TEXT NOT NULL,
            password_encrypted TEXT,
            private_key_encrypted TEXT,
            private_key_passphrase_encrypted TEXT,
            auth_type TEXT NOT NULL DEFAULT 'Password' CHECK (auth_type IN ('Password', 'PrivateKey')),
            socks5_port INTEGER NOT NULL DEFAULT 10800,
            http_port INTEGER NOT NULL DEFAULT 8080,
            group_order INTEGER NOT NULL DEFAULT 0,
            group_name TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_servers_group ON servers(group_name, group_order);
        "
    ).map_err(AppError::Database)?;

    Ok(())
}

/// Initialize default settings if they don't exist.
pub fn init_default_settings(conn: &Connection) -> AppResult<()> {
    let defaults = [
        ("default_socks5_port", "10800"),
        ("default_http_port", "8080"),
        ("auto_reconnect_enabled", "true"),
        ("health_check_interval_secs", "30"),
        ("consecutive_failure_threshold", "3"),
        ("reconnect_max_backoff_secs", "60"),
        ("active_traffic_exempt", "true"),
        ("failover_enabled", "true"),
        ("failover_threshold", "3"),
        ("log_level", "Info"),
        ("auto_start", "false"),
        ("minimize_to_tray", "true"),
    ];

    for (key, value) in &defaults {
        conn.execute(
            "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
            rusqlite::params![key, value],
        )
        .map_err(AppError::Database)?;
    }

    Ok(())
}
