"""
SSHProxy - PyInstaller build script with version management
Run: python build.py
Output: dist/SSHProxy_vX.Y.Z.exe (old versions preserved in versions/)
"""
import subprocess
import sys
import os
import shutil
import re
import json
from datetime import datetime

ROOT = os.path.dirname(os.path.abspath(__file__))
VERSION_FILE = os.path.join(ROOT, "version.json")

def get_version():
    """Load version from version.json, or create it."""
    if os.path.exists(VERSION_FILE):
        with open(VERSION_FILE, "r", encoding="utf-8") as f:
            return json.load(f)
    # Initial version
    v = {"version": "1.0.0", "builds": []}
    save_version(v)
    return v

def save_version(v):
    with open(VERSION_FILE, "w", encoding="utf-8") as f:
        json.dump(v, f, indent=2, ensure_ascii=False)

def bump_version(v):
    """Bump patch version: 1.0.0 -> 1.0.1"""
    parts = v["version"].split(".")
    parts[2] = str(int(parts[2]) + 1)
    v["version"] = ".".join(parts)
    return v

def main():
    # Check PyInstaller
    try:
        import PyInstaller
    except ImportError:
        print("Installing PyInstaller...")
        subprocess.check_call([sys.executable, "-m", "pip", "install", "pyinstaller"])

    # Load and bump version
    v = get_version()
    old_version = v["version"]
    bump_version(v)
    new_version = v["version"]

    # Clean previous build
    for d in ["build", "dist"]:
        p = os.path.join(ROOT, d)
        if os.path.exists(p):
            shutil.rmtree(p)

    # Build command
    cmd = [
        sys.executable, "-m", "PyInstaller",
        "--onefile",
        "--windowed",
        "--name", "SSHProxy",
        "--icon", "sshproxy.ico",
        "--add-data", "core;core",
        "--add-data", "db.py;.",
        "--add-data", "config.py;.",
        "--add-data", "server_edit_dialog.py;.",
        "--add-data", "sshproxy.ico;.",
        "--hidden-import", "customtkinter",
        "--hidden-import", "paramiko",
        "--hidden-import", "psutil",
        "--hidden-import", "cryptography",
        "--hidden-import", "db",
        "--hidden-import", "config",
        "--hidden-import", "server_edit_dialog",
        "--hidden-import", "core.ssh_manager",
        "--hidden-import", "core.tunnel_manager",
        "--hidden-import", "core.monitor",
        "--hidden-import", "core.config",
        "--collect-all", "customtkinter",
        "main.py",
    ]

    # Update APP_VERSION in main.py BEFORE building so the exe has correct version
    main_py = os.path.join(ROOT, "main.py")
    with open(main_py, "r", encoding="utf-8") as f:
        content = f.read()
    content = re.sub(r'APP_VERSION = "[^"]*"', f'APP_VERSION = "{new_version}"', content)
    with open(main_py, "w", encoding="utf-8") as f:
        f.write(content)

    print(f"Building SSHProxy v{new_version} ...")
    print(" ".join(cmd))
    subprocess.check_call(cmd)

    exe_path = os.path.join(ROOT, "dist", "SSHProxy.exe")
    if os.path.exists(exe_path):
        size_mb = os.path.getsize(exe_path) / (1024 * 1024)

        # Output to SSHProxy_versions on desktop
        desktop = os.path.join(os.path.expanduser("~"), "Desktop")
        versions_dir = os.path.join(desktop, "SSHProxy_versions")
        os.makedirs(versions_dir, exist_ok=True)

        # Copy new exe with versioned name only
        versioned_name = f"SSHProxy_v{new_version}.exe"
        versioned_path = os.path.join(versions_dir, versioned_name)
        # Remove old if same name exists
        if os.path.exists(versioned_path):
            os.remove(versioned_path)
        shutil.copy2(exe_path, versioned_path)

        # Record build
        v["builds"].append({
            "version": new_version,
            "timestamp": datetime.now().isoformat(),
            "size_mb": round(size_mb, 1),
        })
        save_version(v)

        print(f"\n[OK] Build successful!")
        print(f"   Version: v{new_version}")
        print(f"   Output: {versioned_path}")
        print(f"   Size: {size_mb:.1f} MB")
    else:
        print("\n[FAIL] Build failed - exe not found")
        sys.exit(1)


if __name__ == "__main__":
    main()
