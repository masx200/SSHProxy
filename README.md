# SSHProxy v3.0.0

将 SSH 服务器转换为本地 SOCKS5 / HTTP 代理的桌面工具。

## 特性

- 🚀 **双协议代理** — 同时支持 SOCKS5 和 HTTP CONNECT 协议
- 🔒 **密码安全** — AES-256-GCM 加密存储，HKDF 从机器 UID 派生密钥
- 🔄 **智能重连** — 3 次连续失败才判定断连，活跃流量期间跳过健康检查
- 🔀 **故障切换** — 自动切换到备选服务器，保持代理不中断
- 📊 **实时流量** — 上传/下载速率、活跃连接数实时监控
- 🖥️ **系统托盘** — 最小化到托盘，后台静默运行
- 💾 **SQLite 存储** — 服务器配置和设置本地持久化

## 技术栈

| 层 | 技术 |
|---|------|
| 框架 | Tauri v2 |
| 后端 | Rust (russh 0.49, rusqlite, tokio) |
| 前端 | React + TypeScript |
| UI | Tailwind CSS + shadcn/ui |
| 构建 | Vite |

## 开发

```bash
# 安装前端依赖
npm install

# 开发模式
npx tauri dev

# 生产构建
npx tauri build
```

## 与 v2.x (Python) 的区别

| | v2.x (Python) | v3.0 (Rust) |
|---|---|---|
| 运行时 | Python + CustomTkinter | 原生二进制 |
| 体积 | ~50MB (含 Python) | ~4MB 安装包 |
| SSH 库 | paramiko | russh |
| 健康检查 | `send_ignore()` 单次失败即重连 | TCP 超时 + 3 次连续失败 |
| 密码存储 | 明文 / 简单加密 | AES-256-GCM + HKDF |
| 内存占用 | ~80MB | ~10MB |

## 许可证

MIT License
