"""
Core configuration, database schema, and constants.
"""
import os
import sys
import json
from cryptography.fernet import Fernet

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
DB_PATH = os.path.join(BASE_DIR, "..", "sshproxy.db")
SETTINGS_PATH = os.path.join(BASE_DIR, "..", "settings.json")

# Default port configuration
DEFAULT_SOCKS_PORT = 10800
DEFAULT_HTTP_PORT = 8080

def load_settings() -> dict:
    """Load settings from JSON file. Returns defaults if not found."""
    defaults = {
        "socks_port": DEFAULT_SOCKS_PORT,
        "http_port": DEFAULT_HTTP_PORT,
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

# Encryption key derived from machine fingerprint
def _get_fernet():
    import hashlib, base64
    seed = f"{os.environ.get('USERNAME', 'user')}-{os.environ.get('COMPUTERNAME', 'host')}-sshproxy".encode()
    key = hashlib.sha256(seed).digest()[:32]
    fer_key = base64.urlsafe_b64encode(key)
    return Fernet(fer_key)

_fernet = _get_fernet()

def encrypt_password(pwd: str) -> str:
    return _fernet.encrypt(pwd.encode()).decode()

def decrypt_password(enc: str) -> str:
    return _fernet.decrypt(enc.encode()).decode()
