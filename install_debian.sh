#!/bin/bash
# SSHProxy Web UI - Debian 12 一键安装并打包为单文件
# 用法: chmod +x install_debian.sh && sudo ./install_debian.sh
# 产出: /opt/sshproxy/SSHProxy (单文件二进制, ~15MB)

set -e

echo "=== SSHProxy Web UI 安装 + 打包 ==="

if [ "$EUID" -ne 0 ]; then
  echo "请使用 sudo 运行此脚本"
  exit 1
fi

INSTALL_DIR="/opt/sshproxy"

# [1/5] 安装系统依赖 (PyInstaller 需要 gcc/zlib)
echo "[1/5] 安装系统依赖..."
apt-get update -qq
apt-get install -y -qq python3 python3-pip python3-venv gcc zlib1g-dev > /dev/null

# [2/5] 创建安装目录并复制文件
echo "[2/5] 复制文件到 $INSTALL_DIR ..."
mkdir -p "$INSTALL_DIR/src/core" "$INSTALL_DIR/src/web"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
cp "$SCRIPT_DIR/config.py" "$INSTALL_DIR/src/"
cp "$SCRIPT_DIR/db.py" "$INSTALL_DIR/src/"
cp "$SCRIPT_DIR/web_app.py" "$INSTALL_DIR/src/"
cp -r "$SCRIPT_DIR/core"/* "$INSTALL_DIR/src/core/"
cp -r "$SCRIPT_DIR/web"/* "$INSTALL_DIR/src/web/"
cp "$SCRIPT_DIR/sshproxy.db" "$INSTALL_DIR/src/" 2>/dev/null || true
cp "$SCRIPT_DIR/settings.json" "$INSTALL_DIR/src/" 2>/dev/null || true

# [3/5] 创建 venv 并安装依赖
echo "[3/5] 创建虚拟环境并安装依赖..."
python3 -m venv "$INSTALL_DIR/venv"
"$INSTALL_DIR/venv/bin/pip" install -q --upgrade pip
"$INSTALL_DIR/venv/bin/pip" install -q \
  fastapi uvicorn paramiko cryptography websockets \
  pyinstaller

# [4/5] PyInstaller 打包
echo "[4/5] PyInstaller 打包中 (可能需要 1-2 分钟)..."
cd "$INSTALL_DIR/src"

# 创建 spec 文件
cat > sshproxy.spec << 'SPECEOF'
# -*- mode: python ; coding: utf-8 -*-
import os
a = Analysis(
    ['web_app.py'],
    pathex=[],
    binaries=[],
    datas=[
        ('web/index.html', 'web'),
    ],
    hiddenimports=[
        'uvicorn.logging',
        'uvicorn.loops',
        'uvicorn.loops.auto',
        'uvicorn.protocols',
        'uvicorn.protocols.http',
        'uvicorn.protocols.http.auto',
        'uvicorn.protocols.websockets',
        'uvicorn.protocols.websockets.auto',
        'uvicorn.lifespan',
        'uvicorn.lifespan.on',
        'multipart',
    ],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[],
    noarchive=False,
)
pyz = PYZ(a.pure)
exe = EXE(
    pyz, a.scripts, a.binaries, a.datas,
    [],
    name='SSHProxy',
    debug=False,
    bootloader_ignore_signals=False,
    strip=True,
    upx=True,
    console=True,
)
SPECEOF

"$INSTALL_DIR/venv/bin/pyinstaller" --distpath "$INSTALL_DIR/dist" --workpath "$INSTALL_DIR/build" --clean -y sshproxy.spec

# [5/5] 安装为系统服务
echo "[5/5] 创建 systemd 服务..."

# 复制数据库和配置到运行目录 (exe 旁边)
cp -n "$INSTALL_DIR/src/sshproxy.db" "$INSTALL_DIR/dist/SSHProxy/" 2>/dev/null || true
cp -n "$INSTALL_DIR/src/settings.json" "$INSTALL_DIR/dist/SSHProxy/" 2>/dev/null || true

cat > /etc/systemd/system/sshproxy.service << EOF
[Unit]
Description=SSHProxy Web UI
After=network.target

[Service]
Type=simple
User=root
WorkingDirectory=$INSTALL_DIR/dist/SSHProxy
ExecStart=$INSTALL_DIR/dist/SSHProxy/SSHProxy --host 0.0.0.0 --port 8888
Restart=always
RestartSec=5
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable sshproxy
systemctl start sshproxy

# 清理构建缓存
rm -rf "$INSTALL_DIR/build" "$INSTALL_DIR/src"

# 显示结果
EXE_SIZE=$(du -h "$INSTALL_DIR/dist/SSHProxy/SSHProxy" | cut -f1)
HOST_IP=$(hostname -I | awk '{print $1}')

echo ""
echo "========================================="
echo "  SSHProxy 安装完成!"
echo "========================================="
echo ""
echo "  二进制文件: $INSTALL_DIR/dist/SSHProxy/SSHProxy ($EXE_SIZE)"
echo "  访问地址:   http://$HOST_IP:8888"
echo ""
echo "  服务管理:"
echo "    systemctl status sshproxy    查看状态"
echo "    systemctl restart sshproxy   重启"
echo "    systemctl stop sshproxy      停止"
echo "    journalctl -u sshproxy -f    查看日志"
echo ""
echo "  搬运到其他 Linux 机器:"
echo "    直接复制 dist/SSHProxy/ 整个目录即可"
echo "    (含可执行文件 + 数据库 + 配置)"
echo "========================================="
