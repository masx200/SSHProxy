-- SSHProxy v3 Database Schema
-- Version: 1

-- Servers table: stores SSH server configurations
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

-- Settings table: application settings as key-value pairs
CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- Index for faster server lookups by group
CREATE INDEX IF NOT EXISTS idx_servers_group ON servers(group_name, group_order);
