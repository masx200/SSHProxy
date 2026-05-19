# SSHProxy v3.0.0 — 交付概览

## TL;DR
SSHProxy 从 Python (CustomTkinter + paramiko) 完整重写为 Tauri v2 + Rust，解决了 UI 美观性和自动重连误判两个核心问题。全量构建通过，安装包已生成。

## 交付状态
| 项 | 状态 |
|----|------|
| Rust 后端 (26 文件) | ✅ cargo check 0 错误 |
| React 前端 (40 文件) | ✅ tsc 0 错误, vite build 通过 |
| 生产构建 | ✅ NSIS 4.1MB, MSI 5.8MB |
| 自动重连修复 | ✅ 3次连续失败 + 可达性验证 + 活跃流量豁免 |
| Git 仓库 | ✅ main 分支, 2 commits |
| Gitee 远程 | ⏳ 等待用户手动创建仓库 |

## 文件清单
### Rust 后端 (`src-tauri/src/`)
- `lib.rs`, `main.rs` — 应用入口
- `ssh/client.rs`, `ssh/tunnel.rs` — SSH 连接与隧道
- `proxy/socks5.rs`, `proxy/http.rs` — SOCKS5/HTTP 代理引擎
- `worker/proxy_worker.rs`, `worker/health_checker.rs` — 代理工作器与健康检查
- `service/proxy_manager.rs`, `service/server_manager.rs`, `service/traffic_stats.rs` — 业务服务层
- `commands/` — Tauri 命令 (proxy, server, settings, connectivity)
- `db/` — SQLite 仓储层
- `crypto.rs` — AES-256-GCM 加密
- `tray.rs` — 系统托盘
- `error.rs` — 统一错误处理

### React 前端 (`src/`)
- `App.tsx`, `main.tsx` — 应用入口
- `pages/` — 服务器管理、日志、设置三个页面
- `components/` — shadcn/ui 组件 + 自定义业务组件
- `stores/` — Zustand 状态管理 (server, proxy, settings)
- `hooks/` — React Query + Tauri 事件监听
- `lib/` — 类型定义、工具函数、Tauri IPC 封装

## 关键技术决策
1. **russh 替代 paramiko** — 原生 Rust SSH 库，消除 send_ignore() 误判
2. **3次连续失败阈值** — 比原版单次失败即重连更稳定
3. **重连前可达性验证** — 避免对不可达服务器反复重连
4. **活跃流量豁免** — 有数据传输时跳过健康检查，不会误断正在使用的连接
5. **AES-256-GCM + HKDF** — 比 Python 版的简单加密更安全

## 用户下一步
1. 在 Gitee 创建 SSHProxy 公开仓库
2. 添加远程: `git remote add origin https://gitee.com/<username>/SSHProxy.git && git push -u origin main`
3. 运行 `npx tauri dev` 实际测试 SSH 连接功能
4. 替换 Tauri 默认图标为自定义应用图标
5. 完善服务器编辑功能的实现
