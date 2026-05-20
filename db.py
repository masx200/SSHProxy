"""
Database management for server configurations.
"""
import os
import sqlite3
from datetime import datetime

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
import config

def init_db():
    os.makedirs(os.path.dirname(config.DB_PATH), exist_ok=True)
    conn = sqlite3.connect(config.DB_PATH)
    conn.execute("""
        CREATE TABLE IF NOT EXISTS servers (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            host TEXT NOT NULL,
            port INTEGER DEFAULT 22,
            username TEXT NOT NULL,
            password TEXT,
            key_file TEXT,
            auth_type TEXT DEFAULT 'password',
            traffic_upload INTEGER DEFAULT 0,
            traffic_download INTEGER DEFAULT 0,
            traffic_reset_at TEXT,
            created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
        )
    """)
    # Migration: add columns if missing
    cols = [r[1] for r in conn.execute("PRAGMA table_info(servers)").fetchall()]
    if "traffic_upload" not in cols:
        conn.execute("ALTER TABLE servers ADD COLUMN traffic_upload INTEGER DEFAULT 0")
    if "traffic_download" not in cols:
        conn.execute("ALTER TABLE servers ADD COLUMN traffic_download INTEGER DEFAULT 0")
    if "traffic_reset_at" not in cols:
        conn.execute("ALTER TABLE servers ADD COLUMN traffic_reset_at TEXT")
    conn.commit()
    conn.close()


def get_all_servers() -> list:
    conn = sqlite3.connect(config.DB_PATH)
    conn.row_factory = sqlite3.Row
    rows = conn.execute("SELECT * FROM servers ORDER BY id").fetchall()
    conn.close()
    return [dict(r) for r in rows]


def get_server_by_id(sid: int) -> dict:
    conn = sqlite3.connect(config.DB_PATH)
    conn.row_factory = sqlite3.Row
    row = conn.execute("SELECT * FROM servers WHERE id = ?", (sid,)).fetchone()
    conn.close()
    return dict(row) if row else None


def add_server(name: str, host: str, port: int, username: str, password: str = None, key_file: str = None, auth_type: str = "password") -> int:
    enc_pwd = config.encrypt_password(password) if password else None
    conn = sqlite3.connect(config.DB_PATH)
    cur = conn.execute(
        "INSERT INTO servers (name, host, port, username, password, key_file, auth_type) VALUES (?, ?, ?, ?, ?, ?, ?)",
        (name, host, port, username, enc_pwd, key_file, auth_type)
    )
    sid = cur.lastrowid
    conn.commit()
    conn.close()
    return sid


def update_server(sid: int, name: str, host: str, port: int, username: str, password: str = None, key_file: str = None, auth_type: str = "password", password_changed: bool = True):
    if password_changed and password:
        enc_pwd = config.encrypt_password(password)
    elif password_changed and not password:
        enc_pwd = None
    else:
        # Keep existing password
        conn = sqlite3.connect(config.DB_PATH)
        conn.execute(
            "UPDATE servers SET name=?, host=?, port=?, username=?, key_file=?, auth_type=? WHERE id=?",
            (name, host, port, username, key_file, auth_type, sid)
        )
        conn.commit()
        conn.close()
        return

    conn = sqlite3.connect(config.DB_PATH)
    conn.execute(
        "UPDATE servers SET name=?, host=?, port=?, username=?, password=?, key_file=?, auth_type=? WHERE id=?",
        (name, host, port, username, enc_pwd, key_file, auth_type, sid)
    )
    conn.commit()
    conn.close()


def delete_server(sid: int):
    conn = sqlite3.connect(config.DB_PATH)
    conn.execute("DELETE FROM servers WHERE id=?", (sid,))
    conn.commit()
    conn.close()


def reset_traffic(sid: int):
    """Reset traffic counters for a server and record the reset timestamp."""
    now = datetime.now().strftime("%Y-%m-%d %H:%M:%S")
    conn = sqlite3.connect(config.DB_PATH)
    conn.execute(
        "UPDATE servers SET traffic_upload=0, traffic_download=0, traffic_reset_at=? WHERE id=?",
        (now, sid)
    )
    conn.commit()
    conn.close()
    return now


def update_traffic(sid: int, upload_bytes: int, download_bytes: int):
    """Update cumulative traffic counters for a server."""
    conn = sqlite3.connect(config.DB_PATH)
    conn.execute(
        "UPDATE servers SET traffic_upload=traffic_upload+?, traffic_download=traffic_download+? WHERE id=?",
        (upload_bytes, download_bytes, sid)
    )
    conn.commit()
    conn.close()


def get_decrypted_password(enc_pwd: str) -> str:
    return config.decrypt_password(enc_pwd)


# ── SSH Server Users ───────────────────────────────────────────

def _ensure_ssh_users_table(conn):
    """Create ssh_users table if it doesn't exist."""
    conn.execute("""
        CREATE TABLE IF NOT EXISTS ssh_users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT NOT NULL UNIQUE,
            password TEXT NOT NULL,
            created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
        )
    """)
    conn.commit()


def get_ssh_users() -> list:
    """Return all SSH server users as list of dicts."""
    conn = sqlite3.connect(config.DB_PATH)
    _ensure_ssh_users_table(conn)
    conn.row_factory = sqlite3.Row
    rows = conn.execute("SELECT * FROM ssh_users ORDER BY id").fetchall()
    conn.close()
    return [dict(r) for r in rows]


def get_ssh_user_passwords() -> dict:
    """Return dict of username -> decrypted password for SSH server auth."""
    users = get_ssh_users()
    result = {}
    for u in users:
        try:
            result[u["username"]] = config.decrypt_password(u["password"])
        except Exception:
            pass
    return result


def add_ssh_user(username: str, password: str) -> int:
    """Add an SSH server user. Returns the new user ID."""
    enc_pwd = config.encrypt_password(password)
    conn = sqlite3.connect(config.DB_PATH)
    _ensure_ssh_users_table(conn)
    cur = conn.execute(
        "INSERT INTO ssh_users (username, password) VALUES (?, ?)",
        (username, enc_pwd),
    )
    sid = cur.lastrowid
    conn.commit()
    conn.close()
    return sid


def update_ssh_user(uid: int, username: str = None, password: str = None):
    """Update an SSH server user. Only updates provided fields."""
    conn = sqlite3.connect(config.DB_PATH)
    _ensure_ssh_users_table(conn)
    if username and password:
        enc_pwd = config.encrypt_password(password)
        conn.execute(
            "UPDATE ssh_users SET username=?, password=? WHERE id=?",
            (username, enc_pwd, uid),
        )
    elif username:
        conn.execute("UPDATE ssh_users SET username=? WHERE id=?", (username, uid))
    elif password:
        enc_pwd = config.encrypt_password(password)
        conn.execute("UPDATE ssh_users SET password=? WHERE id=?", (enc_pwd, uid))
    conn.commit()
    conn.close()


def delete_ssh_user(uid: int):
    """Delete an SSH server user."""
    conn = sqlite3.connect(config.DB_PATH)
    _ensure_ssh_users_table(conn)
    conn.execute("DELETE FROM ssh_users WHERE id=?", (uid,))
    conn.commit()
    conn.close()
