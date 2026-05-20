"""
Configuration, database schema, and constants.
"""
import os
import sys
import json
from cryptography.fernet import Fernet

def _app_dir():
    """Get the application directory — works both in dev and PyInstaller onefile mode."""
    if getattr(sys, 'frozen', False):
        # PyInstaller onefile: use the exe's directory
        return os.path.dirname(sys.executable)
    else:
        return os.path.dirname(os.path.abspath(__file__))

BASE_DIR = _app_dir()
DB_PATH = os.path.join(BASE_DIR, "sshproxy.db")
SETTINGS_PATH = os.path.join(BASE_DIR, "settings.json")

# Default port configuration
DEFAULT_SOCKS_PORT = 10800
DEFAULT_HTTP_PORT = 8080

def load_settings() -> dict:
    """Load settings from JSON file. Returns defaults if not found."""
    defaults = {
        "socks_port": DEFAULT_SOCKS_PORT,
        "http_port": DEFAULT_HTTP_PORT,
        "auto_reconnect": True,
        "failover": False,
        "failover_threshold": 5,
        "ssh_server_port": 2222,
        "ssh_server_enabled": False,
    }
    if os.path.exists(SETTINGS_PATH):
        try:
            with open(SETTINGS_PATH, "r", encoding="utf-8") as f:
                saved = json.load(f)
            defaults.update(saved)
        except Exception:
            pass
    return defaults

def save_settings(settings: dict):
    """Save settings to JSON file."""
    with open(SETTINGS_PATH, "w", encoding="utf-8") as f:
        json.dump(settings, f, indent=2, ensure_ascii=False)

# Fixed encryption key — portable across machines
# Database can be copied to another PC and passwords still work
_FERNET_KEY = b'8p4UToI3DFPPdTSUh8CFhaYQ3ZZh5y4pXt5YzugfG4g='
_fernet = Fernet(_FERNET_KEY)

def encrypt_password(pwd: str) -> str:
    return _fernet.encrypt(pwd.encode()).decode()

def decrypt_password(enc: str) -> str:
    return _fernet.decrypt(enc.encode()).decode()

def try_migrate_passwords():
    """Try to re-encrypt passwords from old machine-specific key to new fixed key.
    Called once at startup. Silently re-encrypts any passwords that decrypt with old key."""
    import hashlib, base64
    # Build old machine-specific fernet
    old_seed = f"{os.environ.get('USERNAME', 'user')}-{os.environ.get('COMPUTERNAME', 'host')}-sshproxy".encode()
    old_key = base64.urlsafe_b64encode(hashlib.sha256(old_seed).digest())
    try:
        old_fernet = Fernet(old_key)
    except Exception:
        return  # can't build old key, skip

    import sqlite3
    db_path = DB_PATH
    if not os.path.exists(db_path):
        return
    try:
        conn = sqlite3.connect(db_path)
        rows = conn.execute("SELECT id, password FROM servers WHERE password IS NOT NULL").fetchall()
        updated = []
        for sid, enc_pwd in rows:
            try:
                # Try new key first — if it works, no migration needed
                _fernet.decrypt(enc_pwd.encode())
                continue
            except Exception:
                pass
            try:
                # Try old key
                plain = old_fernet.decrypt(enc_pwd.encode()).decode()
                new_enc = _fernet.encrypt(plain.encode()).decode()
                updated.append((new_enc, sid))
            except Exception:
                # Neither key works — password is lost, clear it
                updated.append((None, sid))
        if updated:
            for new_enc, sid in updated:
                conn.execute("UPDATE servers SET password=? WHERE id=?", (new_enc, sid))
            conn.commit()
        conn.close()
    except Exception:
        pass
