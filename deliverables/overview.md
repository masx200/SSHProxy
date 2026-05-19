# SSHProxy v3.0.0 — 交付总结

**项目**: SSHProxy — 将 SSH 服务器转换为 SOCKS5/HTTP 代理的桌面工具
**版本**: 3.0.0 (Tauri + Rust 重写)
**交付日期**: 2026-05-19

---

## TL;DR

完成 SSHProxy 从 Python+CustomTkinter 到 Tauri+Rust 的全量重写，包含自动重连 Bug 修复，生成 NSIS 和 MSI 安装包，Git 仓库已初始化。

## 交付概览

| 项目 | 状态 |
|------|------|
| 构建状态 | ✅ 全量构建成功 (0 错误, 14 dead_code 警告) |
| NSIS 安装包 | ✅ SSHProxy_3.0.0_x64-setup.exe (4.1MB) |
| MSI 安装包 | ✅ SSHProxy_3.0.0_x64_en-US.msi (5.8MB) |
| 自动重连修复 | ✅ TCP 超时 + 3 次连续失败 + 可达性验证 + 活跃流量豁免 |
| Git 仓库 | ✅ main 分支, 2 次提交 |

## 核心改进（v2 → v3）

| 维度 | v2 (Python) | v3 (Tauri+Rust) |
|------|------------|-----------------|
| 运行时 | Python 解释器 | 原生二进制, 无依赖 |
| UI 框架 | CustomTkinter | React + shadcn/ui |
| SSH 库 | paramiko | russh 0.49 |
| 连接检测 | send_ignore() 误报 | TCP 超时 + 3 次连续失败 |
| 分发方式 | .py 脚本 | NSIS/MSI 安装包 |
| 安装包大小 | N/A | 4.1MB (NSIS) |

## 自动重连 Bug 修复详情

**根因**: Python v2 使用 `send_ignore()` 检测连接状态，某些 SSH 服务器不支持此消息类型，导致健康检查误报断开。

**v3 修复方案**:
1. **TCP 层读超时检测** — 不依赖 SSH 协议层消息
2. **3 次连续失败** 才判定断开 — 避免单次网络抖动误判
3. **重连前验证服务器可达性** — 避免对不可达服务器无效重连
4. **关闭旧连接再建新连接** — 防止连接泄漏
5. **活跃流量豁免** — 传输数据时跳过健康检查

## 技术栈

- **后端**: Rust + Tauri v2 + russh 0.49
- **前端**: React + TypeScript + Tailwind CSS + shadcn/ui
- **构建**: Vite + Tauri CLI v2.11.2
- **目标平台**: Windows x64

## 文件清单

```
E:\workbuddy\sshproxy-tauri\
├── src-tauri/
│   ├── src/
│   │   ├── main.rs              # Tauri 入口
│   │   ├── ssh/                 # SSH 连接管理
│   │   ├── proxy/               # SOCKS5/HTTP 代理
│   │   ├── worker/              # 代理工作线程
│   │   │   └── health_checker.rs  # 健康检查（含自动重连修复）
│   │   └── config/             # 配置管理
│   ├── Cargo.toml
│   └── tauri.conf.json
├── src/                         # React 前端
│   ├── components/              # UI 组件
│   ├── hooks/                   # React hooks
│   ├── pages/                   # 页面
│   └── lib/                     # 工具函数
├── package.json
├── vite.config.ts
├── tailwind.config.js
├── tsconfig.json
├── .gitignore
└── README.md
```

## 构建产物

| 文件 | 大小 | 路径 |
|------|------|------|
| 可执行文件 | 17MB | `src-tauri/target/release/sshproxy-tauri.exe` |
| NSIS 安装包 | 4.1MB | `src-tauri/target/release/bundle/nsis/SSHProxy_3.0.0_x64-setup.exe` |
| MSI 安装包 | 5.8MB | `src-tauri/target/release/bundle/msi/SSHProxy_3.0.0_x64_en-US.msi` |

## 用户下一步

1. **安装测试** — 运行 `SSHProxy_3.0.0_x64-setup.exe`，连接实际 SSH 服务器验证功能
2. **创建 Gitee 仓库** — 在 Gitee 创建 `SSHProxy` 公开仓库后执行:
   ```bash
   cd E:\workbuddy\sshproxy-tauri
   git remote add origin https://gitee.com/<你的用户名>/SSHProxy.git
   git push -u origin main
   ```
3. **应用图标** — 当前为 Tauri 默认图标，建议设计正式图标后替换 `src-tauri/icons/` 目录
4. **完善编辑服务器** — 当前编辑服务器功能的保存逻辑待完善
5. **实际功能验证** — 重点测试: 代理连接、SOCKS5/HTTP 切换、自动重连、流量统计
