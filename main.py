"""
SSHProxy - Main Application (v2 UI Refactor)
Two-column layout:
  Left:  server list (name, IP:port, traffic) — big fonts, dblclick → detail popup
  Right: active connection dashboard — always shows the running server, never follows selection
Settings hidden behind a button.
"""
import os, sys, socket
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import customtkinter as ctk, threading, queue, time, traceback, logging
import tkinter as tk
import tkinter.messagebox as messagebox
from typing import Optional
from datetime import datetime

from core.ssh_manager import SSHManager, test_connectivity
from core.tunnel_manager import SOCKS5Server, HTTPProxyServer, TrafficTracker
from core.monitor import format_speed, format_bytes
import config
from db import (get_all_servers, get_server_by_id, add_server, update_server,
                delete_server, get_decrypted_password, init_db, reset_traffic, update_traffic)
from config import try_migrate_passwords
from server_edit_dialog import ServerEditDialog

ctk.set_appearance_mode("dark")
ctk.set_default_color_theme("blue")

C1 = "#1F6AA5"   # primary
C2 = "#1E1E1E"   # bg
C3 = "#2A2A2E"    # card (lighter for contrast)
C_SEL = "#2B5278"  # selected card bg
C_SEL_BORDER = "#569CD6"  # selected card border
C4 = "#F0F0F0"   # text (brighter, high contrast)
C5 = "#3C3C3C"   # border
C_ON  = "#4EC9B0"
C_OFF = "#A0A0A0"  # lighter gray for visibility
C_ERR = "#F47C7C"  # brighter red
C_WARN= "#E5B96E"
C_FB  = "#1A3A2A"    # connected banner bg
C_FBB = "#2E7D5B"    # connected banner border
C_NB  = "#2A2222"    # not-connected bg
C_NBB = "#5A3333"    # not-connected border

FAILOVER_THRESHOLD = 5
APP_VERSION = "2.1.17"

# ── File logger ────────────────────────────────────────────
def _setup_file_logger():
    """Set up a rotating file logger in the program's running directory."""
    from logging.handlers import RotatingFileHandler
    if getattr(sys, 'frozen', False):
        log_dir = os.path.dirname(sys.executable)
    else:
        log_dir = os.path.dirname(os.path.abspath(__file__))
    log_path = os.path.join(log_dir, "sshproxy.log")
    logger = logging.getLogger("sshproxy")
    logger.setLevel(logging.INFO)
    # Avoid duplicate handlers on reload
    if not logger.handlers:
        fh = RotatingFileHandler(log_path, maxBytes=2*1024*1024, backupCount=3, encoding="utf-8")
        fh.setLevel(logging.INFO)
        fh.setFormatter(logging.Formatter("%(asctime)s %(message)s", datefmt="%Y-%m-%d %H:%M:%S"))
        logger.addHandler(fh)
    return logger

file_logger = _setup_file_logger()


class SSHProxyApp(ctk.CTk):
    def __init__(self):
        super().__init__()
        self.title(f"SSHProxy v{APP_VERSION}")
        self.geometry("1100x720")
        self.minsize(900, 600)
        self._settings = config.load_settings()
        self._workers: dict[int, ServerWorker] = {}
        self._event_queue = queue.Queue()
        self._server_cards: dict[int, dict] = {}
        self._selected_id: Optional[int] = None
        self._log_lines: list[str] = []  # store all log entries for filter
        self._fail_counts: dict[int, int] = {}
        self._poll_job = None
        # Load icon
        if getattr(sys, 'frozen', False):
            icon_path = os.path.join(os.path.dirname(sys.executable), "sshproxy.ico")
        else:
            icon_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "sshproxy.ico")
        if os.path.exists(icon_path):
            try:
                self.iconbitmap(icon_path)
            except Exception:
                pass
        self._build_ui()
        self._init_data()
        self._log(f"SSHProxy v{APP_VERSION} 启动")

    # ── properties ──────────────────────────────────────────────
    @property
    def active_worker(self) -> Optional['ServerWorker']:
        for w in self._workers.values():
            if w.is_running:
                return w
        return None

    @property
    def active_sid(self) -> Optional[int]:
        w = self.active_worker
        return w.sid if w else None

    @property
    def socks_port(self) -> int:
        return self._settings.get("socks_port", config.DEFAULT_SOCKS_PORT)

    @property
    def http_port(self) -> int:
        return self._settings.get("http_port", config.DEFAULT_HTTP_PORT)

    @property
    def auto_reconnect(self) -> bool:
        return self._settings.get("auto_reconnect", True)

    @property
    def failover_enabled(self) -> bool:
        return self._settings.get("failover", False)

    # ── UI ─────────────────────────────────────────────────────
    def _build_ui(self):
        # ── top bar — title + settings button on same line ──
        bar = ctk.CTkFrame(self, height=38, fg_color="#161616", corner_radius=0)
        bar.pack(side="top", fill="x")
        bar.pack_propagate(False)
        ctk.CTkLabel(bar, text=f"SSHProxy v{APP_VERSION}",
                     font=("Segoe UI", 12, "bold"), text_color="#C0C0C0")\
            .pack(side="left", padx=14)
        self.settings_btn = ctk.CTkButton(bar, text="⚙ 设置", width=74, height=26,
                                            font=("Segoe UI", 11),
                                            command=self._open_settings,
                                            fg_color="#3A3A3A", hover_color="#505050")
        self.settings_btn.pack(side="right", padx=12)

        # ── body (two columns) ──
        body = ctk.CTkFrame(self, fg_color=C2)
        body.pack(side="top", fill="both", expand=True)

        # ── LEFT: server list ──
        left = ctk.CTkFrame(body, width=330, fg_color="#1A1A1A")
        left.pack(side="left", fill="y", padx=(0, 1))
        left.pack_propagate(False)

        ctk.CTkLabel(left, text="服务器列表", font=("Segoe UI", 15, "bold"),
                      text_color="#D8D8D8").pack(anchor="w", padx=14, pady=(10, 5))

        self.server_listbox = ctk.CTkScrollableFrame(left, fg_color="transparent")
        self.server_listbox.pack(fill="both", expand=True, padx=6, pady=(0, 6))

        btns = ctk.CTkFrame(left, fg_color="transparent")
        btns.pack(fill="x", padx=10, pady=(0, 10))
        btns.columnconfigure((0,1,2), weight=1)
        self.add_btn = ctk.CTkButton(btns, text="+ 添加", command=self._on_add,
                                      height=28, font=("Segoe UI", 11))
        self.add_btn.grid(row=0, column=0, padx=2, sticky="ew")
        self.edit_btn = ctk.CTkButton(btns, text="✎ 编辑", command=self._on_edit,
                                       height=28, font=("Segoe UI", 11),
                                       fg_color="#505050", hover_color="#636363")
        self.edit_btn.grid(row=0, column=1, padx=2, sticky="ew")
        self.del_btn = ctk.CTkButton(btns, text="🗑 删除", command=self._on_delete,
                                      height=28, font=("Segoe UI", 11),
                                      fg_color="#7A3A2A", hover_color="#A04040")
        self.del_btn.grid(row=0, column=2, padx=2, sticky="ew")

        # ── RIGHT: active-connection dashboard ──
        right = ctk.CTkFrame(body, fg_color=C2)
        right.pack(side="left", fill="both", expand=True)

        self._build_dashboard(right)

        # ── log (bottom of right) ──
        log_label = ctk.CTkLabel(right, text="运行日志", font=("Segoe UI", 12, "bold"),
                                  text_color="#C0C0C0")
        log_label.pack(anchor="w", padx=14, pady=(6, 3))

        # Log filter toolbar
        log_bar = ctk.CTkFrame(right, fg_color="transparent")
        log_bar.pack(fill="x", padx=14, pady=(0, 2))

        self.log_search_var = ctk.StringVar()
        self.log_search_var.trace_add("write", lambda *a: self._refresh_log())
        _search = ctk.CTkEntry(log_bar, textvariable=self.log_search_var,
                                   placeholder_text="搜索...", width=110, height=24,
                                   font=("Segoe UI", 10))
        _search.pack(side="left", padx=(0, 6))

        self.log_filter_var = ctk.StringVar(value="all")
        for text, val in [("全部","all"), ("⚠ 错误","error"), ("SOCKS5","socks5"), ("HTTP","http")]:
            ctk.CTkButton(log_bar, text=text, width=56, height=24,
                          font=("Segoe UI", 10), fg_color="#3C3C3C",
                          command=lambda v=val: self._set_log_filter(v)).pack(side="left", padx=1)

        self.log_autoscroll_var = ctk.BooleanVar(value=True)
        ctk.CTkCheckBox(log_bar, text="自动滚动", variable=self.log_autoscroll_var,
                         font=("Segoe UI", 10)).pack(side="right", padx=(8, 0))

        self.log_text = ctk.CTkTextbox(right, fg_color="#111", text_color="#AADCFE",
                                         font=("Consolas", 11))
        self.log_text.pack(fill="both", expand=True, padx=14, pady=(0, 12))
        self.log_text.configure(state="disabled")
        self.log_text.bind("<Button-3>", self._show_log_menu)

        # status bar
        self.status_bar = ctk.CTkLabel(self, text="就绪", font=("Segoe UI", 12),
                                         text_color="#C8C8C8", anchor="w", height=26)
        self.status_bar.pack(side="bottom", fill="x", padx=14, pady=(0, 3))

    def _build_dashboard(self, parent):
        """Build the right-column dashboard (active connection status)."""
        self.dash_frame = ctk.CTkFrame(parent, fg_color="transparent")
        self.dash_frame.pack(fill="both", expand=True, padx=14, pady=(10, 4))

        # ── connected banner ── compact height: 48px
        self.dash_conn = ctk.CTkFrame(self.dash_frame, corner_radius=8,
                                       border_width=2, height=48)
        self.dash_conn.pack(fill="x", pady=(0, 8))
        self.dash_conn.pack_propagate(False)

        self.dash_dot = ctk.CTkFrame(self.dash_conn, width=12, height=12,
                                      corner_radius=6, fg_color=C_OFF)
        self.dash_dot.pack(side="left", padx=(14, 10))
        self.dash_dot.pack_propagate(False)

        self.dash_title = ctk.CTkLabel(self.dash_conn, text="未连接",
                                         font=("Segoe UI", 14, "bold"),
                                         text_color=C_OFF, anchor="w")
        self.dash_title.pack(side="left", fill="x", expand=True, padx=(0, 12))

        # ── stats grid ──
        stats_outer = ctk.CTkFrame(self.dash_frame, fg_color="#252528", corner_radius=8)
        stats_outer.pack(fill="x", pady=(0, 8))

        self.dash_stats = {}
        grid = ctk.CTkFrame(stats_outer, fg_color="transparent")
        grid.pack(padx=10, pady=8, fill="x")
        for i in range(4):
            grid.columnconfigure(i, weight=1)

        self.dash_stats["status"]       = self._dash_box(grid, 0, 0, "状态",      "未连接")
        self.dash_stats["up_speed"]     = self._dash_box(grid, 0, 1, "↑ 实时上行",  "—")
        self.dash_stats["down_speed"]   = self._dash_box(grid, 0, 2, "↓ 实时下行",  "—")
        self.dash_stats["conn"]         = self._dash_box(grid, 0, 3, "活跃连接数",  "0")
        self.dash_stats["up_session"]   = self._dash_box(grid, 1, 0, "↑ 本次上行",  "0 B")
        self.dash_stats["down_session"] = self._dash_box(grid, 1, 1, "↓ 本次下行",  "0 B")
        self.dash_stats["up_total"]     = self._dash_box(grid, 1, 2, "↑ 累计上行",  "0 B")
        self.dash_stats["down_total"]   = self._dash_box(grid, 1, 3, "↓ 累计下行",  "0 B")

        # ── action buttons ──
        ab = ctk.CTkFrame(self.dash_frame, fg_color="transparent")
        ab.pack(fill="x", pady=(0, 6))
        ab.columnconfigure((0,1,2), weight=1)

        self.start_btn = ctk.CTkButton(ab, text="▶ 启动", height=36,
                                         font=("Segoe UI", 13, "bold"),
                                         fg_color="#2E8B57", hover_color="#3CB371",
                                         command=self._on_start)
        self.start_btn.grid(row=0, column=0, padx=3, sticky="ew")

        self.stop_btn = ctk.CTkButton(ab, text="■ 停止", height=36,
                                        font=("Segoe UI", 13, "bold"),
                                        fg_color="#444", hover_color="#C75050",
                                        command=self._on_stop, state="disabled")
        self.stop_btn.grid(row=0, column=1, padx=3, sticky="ew")

        self.test_btn = ctk.CTkButton(ab, text="🔍 测试", height=36,
                                        font=("Segoe UI", 13),
                                        command=self._on_test, state="disabled")
        self.test_btn.grid(row=0, column=2, padx=3, sticky="ew")

    def _dash_box(self, parent, r, c, title, value):
        f = ctk.CTkFrame(parent, fg_color="#1E1E22", corner_radius=6)
        f.grid(row=r, column=c, padx=3, pady=3, sticky="nsew")
        ctk.CTkLabel(f, text=title, font=("Segoe UI", 10), text_color="#A0A8B8")\
            .pack(pady=(6, 1))
        lbl = ctk.CTkLabel(f, text=value, font=("Segoe UI", 15, "bold"), text_color=C_ON)
        lbl.pack(pady=(0, 6))
        return lbl

    # ── Server list cards ──────────────────────────────────────
    def _refresh_server_list(self):
        for w in self.server_listbox.winfo_children():
            w.destroy()
        self._server_cards.clear()
        try:
            servers = get_all_servers()
        except Exception:
            servers = []
        for srv in servers:
            self._add_server_card(srv)
        self._update_status_bar()
        self._update_dashboard()

    def _add_server_card(self, srv: dict):
        sid = srv["id"]
        frame = ctk.CTkFrame(self.server_listbox, fg_color=C3, corner_radius=7)
        frame.pack(fill="x", padx=4, pady=4)

        # online indicator dot
        is_running = sid in self._workers and self._workers[sid].is_running
        dot = ctk.CTkFrame(frame, width=8, height=8, corner_radius=4,
                            fg_color=C_ON if is_running else C_OFF)
        dot.pack(side="left", padx=(10, 0), pady=10)
        dot.pack_propagate(False)

        info = ctk.CTkFrame(frame, fg_color="transparent")
        info.pack(side="left", fill="both", expand=True, padx=(6, 6), pady=6)

        # Row 1: name (left) + reset time (right)
        name_row = ctk.CTkFrame(info, fg_color="transparent")
        name_row.pack(fill="x")
        name_lbl = ctk.CTkLabel(name_row, text=srv["name"],
                                 font=("Segoe UI", 13, "bold"),
                                 text_color="#E8E8E8", anchor="w")
        name_lbl.pack(side="left")
        reset_at = srv.get("traffic_reset_at", "") or ""
        reset_lbl = ctk.CTkLabel(name_row, text=reset_at if reset_at else "—",
                                  font=("Segoe UI", 9), text_color="#606060", anchor="e")
        reset_lbl.pack(side="right")

        # host (smaller, visible gray)
        host_lbl = ctk.CTkLabel(info, text=srv["host"],
                                 font=("Segoe UI", 11), text_color="#A0A8B0", anchor="w")
        host_lbl.pack(anchor="w")

        # traffic
        up = srv.get("traffic_upload", 0) or 0
        down = srv.get("traffic_download", 0) or 0
        traffic_text = f"↑ {format_bytes(up)}  ↓ {format_bytes(down)}"
        traffic_lbl = ctk.CTkLabel(info, text=traffic_text,
                                    font=("Segoe UI", 10),
                                    text_color="#808890", anchor="w")
        traffic_lbl.pack(anchor="w")

        # fail count badge
        fc_label = None
        fc = self._fail_counts.get(sid, 0)
        if fc > 0:
            fc_label = ctk.CTkLabel(frame, text=f"✗{fc}",
                                     font=("Segoe UI", 9, "bold"),
                                     text_color=C_ERR, width=28)
            fc_label.pack(side="right", padx=(0, 8))

        self._server_cards[sid] = {
            "frame": frame, "traffic_lbl": traffic_lbl, "reset_lbl": reset_lbl,
            "fc_label": fc_label, "dot": dot, "name_lbl": name_lbl, "host_lbl": host_lbl,
            "name_row": name_row,
        }

        # click → select; right-click → context menu
        def on_single(e, s=sid):  self._select_server(s)
        def on_right(e, s=sid):   self._show_context_menu(e, s)
        for widget in (frame, info, name_lbl, host_lbl, traffic_lbl, reset_lbl, dot, name_row):
            widget.bind("<Button-1>", on_single)
            widget.bind("<Button-3>", on_right)

    # ── Selection ──────────────────────────────────────────────
    def _select_server(self, sid: int):
        self._selected_id = sid
        for other_sid, card in self._server_cards.items():
            card["frame"].configure(
                fg_color=C_SEL if other_sid == sid else C3,
                border_width=2 if other_sid == sid else 0,
                border_color=C_SEL_BORDER if other_sid == sid else C3,
            )
        # Update button states based on active worker + selection
        active = self.active_worker
        if active and active.sid == sid:
            self.stop_btn.configure(state="normal", fg_color=C_ERR)
            self.start_btn.configure(state="disabled", fg_color="#444")
            self.test_btn.configure(state="normal")
        else:
            self.stop_btn.configure(state="disabled", fg_color="#444")
            can_start = self._selected_id is not None and active is None
            self.start_btn.configure(state="normal" if can_start else "disabled",
                                      fg_color="#2E8B57" if can_start else "#444")
            self.test_btn.configure(state="normal")

    # ── Right-click context menu ────────────────────────────
    def _show_context_menu(self, event, sid: int):
        self._select_server(sid)
        menu = tk.Menu(self, tearoff=0)
        # Style the menu for dark mode
        menu.configure(bg="#2D2D2D", fg="#D4D4D4", activebackground="#3A3A5C",
                       activeforeground="#FFFFFF", font=("Segoe UI", 11))
        # Check if this server is already running
        active = self.active_worker
        if active and active.sid == sid:
            menu.add_command(label="■ 停止此服务器", command=lambda: self._on_stop())
        else:
            menu.add_command(label="▶ 启动此服务器", command=lambda: self._ctx_start(sid))
        menu.add_separator()
        menu.add_command(label="🔄 清零流量", command=lambda: self._ctx_reset(sid))
        menu.add_command(label="📋 查看详情", command=lambda: self._open_server_detail(sid))
        menu.tk_popup(event.x_root, event.y_root)

    def _ctx_start(self, sid: int):
        """Start a server from context menu: stop current first if needed."""
        active = self.active_worker
        if active and active.sid != sid:
            self._log(f"⚠ 正在停止当前连接 ({active.srv.get('name','?')})...")
            active.stop()
            if active.sid in self._workers:
                del self._workers[active.sid]
            self._refresh_server_list()
            self._update_dashboard()
        srv = get_server_by_id(sid)
        if not srv: return
        self._selected_id = sid
        self._start_worker(sid, srv)

    def _ctx_reset(self, sid: int):
        """Reset traffic for a specific server from context menu."""
        new_time = reset_traffic(sid)
        w = self._workers.get(sid)
        if w and w._tracker:
            w._tracker.reset()
        srv = get_server_by_id(sid)
        name = srv['name'] if srv else str(sid)
        self._log(f"🔄 服务器 '{name}' 流量已清零 ({new_time})")
        self._refresh_server_list()
        self._update_dashboard()

    # ── Dashboard update (follows active_sid, NOT selection) ──
    def _update_dashboard(self):
        w = self.active_worker
        if w and w.is_connected:
            srv = get_server_by_id(w.sid)
            name = srv["name"] if srv else "?"
            host = srv["host"] if srv else "?"
            # banner
            self.dash_conn.configure(fg_color=C_FB, border_color=C_FBB)
            self.dash_dot.configure(fg_color=C_ON)
            self.dash_title.configure(text=f"● 已连接: {name} ({host})", text_color=C_ON)
            self.dash_stats["status"].configure(text="在线", text_color=C_ON)
            # session traffic from tracker
            if w._tracker:
                st = w._tracker.get_stats()
                self.dash_stats["up_speed"].configure(text=format_speed(st.get("upload_speed",0)))
                self.dash_stats["down_speed"].configure(text=format_speed(st.get("download_speed",0)))
                self.dash_stats["up_session"].configure(text=format_bytes(st.get("upload_bytes",0)))
                self.dash_stats["down_session"].configure(text=format_bytes(st.get("download_bytes",0)))
                self.dash_stats["conn"].configure(text=str(st.get("conn_count",0)))
                # Real-time cumulative = DB total + session bytes
                db_up = (srv.get("traffic_upload",0) or 0) if srv else 0
                db_down = (srv.get("traffic_download",0) or 0) if srv else 0
                ses_up = st.get("upload_bytes", 0)
                ses_down = st.get("download_bytes", 0)
                self.dash_stats["up_total"].configure(text=format_bytes(db_up + ses_up))
                self.dash_stats["down_total"].configure(text=format_bytes(db_down + ses_down))
            else:
                # No tracker yet
                if srv:
                    self.dash_stats["up_total"].configure(text=format_bytes(srv.get("traffic_upload",0) or 0))
                    self.dash_stats["down_total"].configure(text=format_bytes(srv.get("traffic_download",0) or 0))
            self.start_btn.configure(state="disabled", fg_color="#444")
            self.stop_btn.configure(state="normal", fg_color=C_ERR)
            self.test_btn.configure(state="normal")
        else:
            # not connected - show selected server info if available
            self.dash_conn.configure(fg_color=C_NB, border_color=C_NBB)
            self.dash_dot.configure(fg_color=C_OFF)
            # Show selected server name/IP when not connected
            sid = self._selected_id
            if sid:
                srv = get_server_by_id(sid)
                if srv:
                    name = srv.get("name", "?")
                    host = srv.get("host", "?")
                    self.dash_title.configure(text=f"○ 未连接: {name} ({host})", text_color=C_OFF)
                else:
                    self.dash_title.configure(text="○ 未连接", text_color=C_OFF)
            else:
                self.dash_title.configure(text="○ 未连接", text_color=C_OFF)
            self.dash_stats["status"].configure(text="离线", text_color=C_OFF)
            for key in ("up_speed","down_speed","up_session","down_session"):
                self.dash_stats[key].configure(text="—")
            self.dash_stats["conn"].configure(text="0")
            # Show selected server's DB totals, or 0
            sid = self._selected_id
            if sid:
                srv = get_server_by_id(sid)
                if srv:
                    self.dash_stats["up_total"].configure(text=format_bytes(srv.get("traffic_upload",0) or 0))
                    self.dash_stats["down_total"].configure(text=format_bytes(srv.get("traffic_download",0) or 0))
                else:
                    self.dash_stats["up_total"].configure(text="0 B")
                    self.dash_stats["down_total"].configure(text="0 B")
            else:
                self.dash_stats["up_total"].configure(text="0 B")
                self.dash_stats["down_total"].configure(text="0 B")
            can_start = self._selected_id is not None
            self.start_btn.configure(state="normal" if can_start else "disabled",
                                      fg_color="#2E8B57" if can_start else "#444")
            self.stop_btn.configure(state="disabled", fg_color="#444")
            self.test_btn.configure(state="normal" if self._selected_id else "disabled")

    # ── Settings popup ─────────────────────────────────────────
    def _open_settings(self):
        dlg = ctk.CTkToplevel(self)
        dlg.title("设置")
        dlg.geometry("360x360")
        dlg.transient(self)
        dlg.grab_set()
        dlg.focus()

        f = ctk.CTkFrame(dlg, fg_color="#222", corner_radius=8)
        f.pack(fill="both", expand=True, padx=12, pady=12)

        ctk.CTkLabel(f, text="代理端口", font=("Segoe UI", 12, "bold"), text_color="#AAA")\
            .pack(anchor="w", padx=12, pady=(10, 4))

        pr = ctk.CTkFrame(f, fg_color="transparent")
        pr.pack(fill="x", padx=12, pady=2)
        ctk.CTkLabel(pr, text="SOCKS5:", width=70, anchor="w").pack(side="left")
        sp_var = ctk.StringVar(value=str(self.socks_port))
        sp_ent = ctk.CTkEntry(pr, textvariable=sp_var, width=80)
        sp_ent.pack(side="left", padx=(0,12))
        ctk.CTkLabel(pr, text="HTTP:", width=55, anchor="w").pack(side="left")
        hp_var = ctk.StringVar(value=str(self.http_port))
        hp_ent = ctk.CTkEntry(pr, textvariable=hp_var, width=80)
        hp_ent.pack(side="left")


        ctk.CTkFrame(f, height=1, fg_color=C5).pack(fill="x", padx=12, pady=6)

        ctk.CTkLabel(f, text="功能设置", font=("Segoe UI", 12, "bold"), text_color="#AAA")\
            .pack(anchor="w", padx=12, pady=(4, 4))

        ar_var = ctk.BooleanVar(value=self.auto_reconnect)
        ctk.CTkCheckBox(f, text="断线自动重连", variable=ar_var, font=("Segoe UI", 11))\
            .pack(anchor="w", padx=12, pady=2)

        fo_var = ctk.BooleanVar(value=self.failover_enabled)
        ctk.CTkCheckBox(f, text="故障切换 (连续失败5次自动切换)", variable=fo_var, font=("Segoe UI", 11))\
            .pack(anchor="w", padx=12, pady=2)

        def _save():
            try:
                sp = int(sp_var.get())
                hp = int(hp_var.get())
                assert 1 <= sp <= 65535 and 1 <= hp <= 65535 and sp != hp
            except Exception:
                self._log("❌ 端口设置无效")
                return
            self._settings["socks_port"] = sp
            self._settings["http_port"] = hp
            self._settings["auto_reconnect"] = ar_var.get()
            self._settings["failover"] = fo_var.get()
            config.save_settings(self._settings)
            self._log(f"✅ 设置已保存: SOCKS5={sp} HTTP={hp} 重连={'开' if ar_var.get() else '关'} 切换={'开' if fo_var.get() else '关'}")
            self._update_dashboard()
            self._update_status_bar()
            dlg.destroy()

        ctk.CTkButton(f, text="保存", command=_save, height=30, font=("Segoe UI", 12))\
            .pack(pady=(8, 4))

    # ── Server detail popup (double-click) ────────────────────
    def _open_server_detail(self, sid: int):
        srv = get_server_by_id(sid)
        if not srv:
            return
        dlg = ctk.CTkToplevel(self)
        dlg.title(f"服务器详情 — {srv['name']}")
        dlg.geometry("420x380")
        dlg.transient(self)
        dlg.grab_set()
        dlg.focus()

        f = ctk.CTkFrame(dlg, fg_color="#222", corner_radius=8)
        f.pack(fill="both", expand=True, padx=12, pady=12)

        info = [
            ("名称", srv.get("name","")),
            ("地址", f"{srv.get('host','')}:{srv.get('port',22)}"),
            ("用户名", srv.get("username","")),
            ("认证方式", srv.get("auth_type","password")),
        ]
        for k, v in info:
            row = ctk.CTkFrame(f, fg_color="transparent")
            row.pack(fill="x", padx=12, pady=3)
            ctk.CTkLabel(row, text=f"{k}:", width=80, anchor="w",
                          font=("Segoe UI", 11), text_color="#888").pack(side="left")
            ctk.CTkLabel(row, text=v, font=("Segoe UI", 11, "bold"), anchor="w").pack(side="left")

        # traffic
        ctk.CTkFrame(f, height=1, fg_color=C5).pack(fill="x", padx=12, pady=6)
        up = srv.get("traffic_upload", 0) or 0
        down = srv.get("traffic_download", 0) or 0
        reset_at = srv.get("traffic_reset_at", "") or "从未清零"
        for label, val in (("累计上行", format_bytes(up)),
                           ("累计下行", format_bytes(down)),
                           ("流量清零时间", reset_at)):
            row = ctk.CTkFrame(f, fg_color="transparent")
            row.pack(fill="x", padx=12, pady=3)
            ctk.CTkLabel(row, text=f"{label}:", width=100, anchor="w",
                          font=("Segoe UI", 11), text_color="#888").pack(side="left")
            ctk.CTkLabel(row, text=val, font=("Segoe UI", 11, "bold"), anchor="w").pack(side="left")

        # reset button
        def _do_reset():
            new_time = reset_traffic(sid)
            # refresh display
            srv2 = get_server_by_id(sid)
            up2 = srv2.get("traffic_upload", 0) or 0
            down2 = srv2.get("traffic_download", 0) or 0
            # find and update labels — just destroy and recreate
            dlg.destroy()
            self._open_server_detail(sid)
            self._log(f"🔄 服务器 '{srv['name']}' 流量已清零 ({new_time})")
            self._refresh_server_list()

        ctk.CTkButton(f, text="🔄 流量清零", command=_do_reset,
                       height=32, font=("Segoe UI", 12),
                       fg_color="#555", hover_color="#666")\
            .pack(pady=(10, 4))

        # close button
        ctk.CTkButton(f, text="关闭", command=dlg.destroy,
                       height=28, font=("Segoe UI", 11),
                       fg_color="#444", hover_color="#555")\
            .pack(pady=(0, 4))

    # ── Init / Poll ───────────────────────────────────────────
    def _init_data(self):
        def _db_init():
            init_db()
            try_migrate_passwords()
        threading.Thread(target=_db_init, daemon=True).start()
        self.after(100, self._refresh_server_list)
        self.after(200, self._start_poll)

    def _start_poll(self):
        self._poll_event_q()
        self._poll_job = self.after(500, self._start_poll)

    def _poll_event_q(self):
        try:
            while True:
                ev = self._event_queue.get_nowait()
                self._handle_event(ev)
        except queue.Empty:
            pass
        # SSH connection count is polled separately every 3s to avoid excessive PowerShell calls

    # ── Event handling ────────────────────────────────────────
    def _handle_event(self, ev: dict):
        t = ev.get("type","")
        sid = ev.get("sid")

        if t == "log":
            self._log(ev["msg"])

        elif t == "status":
            # update card dot
            card = self._server_cards.get(sid)
            if card:
                is_on = ev.get("status","") == "在线"
                try:
                    card["dot"].configure(fg_color=C_ON if is_on else C_OFF)
                except Exception:
                    pass
            # update dashboard if this is the active server
            if self.active_sid == sid:
                self._update_dashboard()
            self._update_status_bar()

        elif t == "traffic":
            # always update dashboard if this is the active server
            if self.active_sid == sid:
                self.dash_stats["up_speed"].configure(text=ev.get("up_speed","—"))
                self.dash_stats["down_speed"].configure(text=ev.get("down_speed","—"))
                self.dash_stats["up_session"].configure(text=ev.get("up_total","0 B"))
                self.dash_stats["down_session"].configure(text=ev.get("down_total","0 B"))
                self.dash_stats["conn"].configure(text=str(ev.get("conn_count",0)))
                # Real-time cumulative = DB total + session bytes
                card = self._server_cards.get(sid)
                if card:
                    srv = get_server_by_id(sid)
                    db_up = (srv.get("traffic_upload",0) or 0) if srv else 0
                    db_down = (srv.get("traffic_download",0) or 0) if srv else 0
                    # Parse session bytes from formatted strings (ev up_total/down_total)
                    # We have raw tracker stats from the worker, so use those directly
                    w = self.active_worker
                    if w and w._tracker:
                        st = w._tracker.get_stats()
                        ses_up = st.get("upload_bytes", 0)
                        ses_down = st.get("download_bytes", 0)
                    else:
                        ses_up = 0
                        ses_down = 0
                    total_up = db_up + ses_up
                    total_down = db_down + ses_down
                    self.dash_stats["up_total"].configure(text=format_bytes(total_up))
                    self.dash_stats["down_total"].configure(text=format_bytes(total_down))
                    # Update card traffic
                    card["traffic_lbl"].configure(
                        text=f"↑ {format_bytes(total_up)}  ↓ {format_bytes(total_down)}")

        elif t == "proxy_ready":
            self._update_dashboard()
            self._refresh_server_list()
            # Log remote server info when connected
            srv = get_server_by_id(sid) if sid else None
            if srv:
                self._log(f"📡 已连接远程服务器: {srv['name']} ({srv['host']}:{srv.get('port',22)})")
                self._log(f"   用户: {srv.get('username','')}  认证: {srv.get('auth_type','password')}")
                self._log(f"   SOCKS5: 0.0.0.0:{ev.get('socks_port','?')}  HTTP: 0.0.0.0:{ev.get('http_port','?')}")

        elif t == "proxy_access":
            dest_addr = ev.get("dest_addr", "?")
            dest_port = ev.get("dest_port", "?")
            proxy_type = ev.get("proxy_type", "?")
            url = ev.get("url")
            if url:
                self._log(f"🔗 [{proxy_type}] → {dest_addr}:{dest_port}  {url}", to_file=False)
            else:
                self._log(f"🔗 [{proxy_type}] → {dest_addr}:{dest_port}", to_file=False)

        elif t == "test_result":
            self._show_test_result(sid, ev["result"])
            # re-enable test btn if this server is selected
            if self._selected_id == sid:
                self.test_btn.configure(state="normal")

        elif t == "worker_stopped":
            was_reconnect = ev.get("reconnect", False)
            if sid in self._workers:
                del self._workers[sid]
            self._refresh_server_list()
            if not was_reconnect:
                self._update_dashboard()
                self._update_status_bar()

        elif t == "connect_failed":
            self._fail_counts[sid] = self._fail_counts.get(sid, 0) + 1
            fc = self._fail_counts[sid]
            card = self._server_cards.get(sid)
            if card:
                # update or create fail count badge
                if card.get("fc_label"):
                    try: card["fc_label"].destroy()
                    except: pass
                fc_lbl = ctk.CTkLabel(card["frame"], text=f"✗{fc}",
                                        font=("Segoe UI", 9, "bold"),
                                        text_color=C_ERR, width=28)
                fc_lbl.pack(side="right", padx=(0,8))
                card["fc_label"] = fc_lbl
            self._try_failover(sid)
            self._update_dashboard()

    # ── CRUD ──────────────────────────────────────────────────
    def _on_add(self):
        dlg = ServerEditDialog(self, on_save=self._save_new_server)
        self.wait_window(dlg)

    def _save_new_server(self, data: dict):
        try:
            sid = add_server(data["name"], data["host"], data["port"],
                             data["username"], data["password"],
                             data.get("key_file"), data["auth_type"])
            self._log(f"✅ 服务器 '{data['name']}' 已添加 (ID={sid})")
            self._refresh_server_list()
        except Exception as e:
            self._log(f"❌ 添加失败: {e}")

    def _on_edit(self):
        if self._selected_id is None: return
        srv = get_server_by_id(self._selected_id)
        if not srv: return
        dlg = ServerEditDialog(self, server_data=srv, on_save=self._apply_edit)

    def _apply_edit(self, data: dict):
        try:
            update_server(self._selected_id, data["name"], data["host"], data["port"],
                          data["username"], data["password"], data.get("key_file"),
                          data["auth_type"], data.get("password_changed", True))
            self._log(f"✅ 服务器 '{data['name']}' 已更新")
            self._refresh_server_list()
        except Exception as e:
            self._log(f"❌ 更新失败: {e}")

    def _on_delete(self):
        if self._selected_id is None: return
        sid = self._selected_id
        srv = get_server_by_id(sid)
        name = srv["name"] if srv else str(sid)
        if sid in self._workers:
            self._workers[sid].stop()
            del self._workers[sid]
        try:
            delete_server(sid)
            self._log(f"🗑 服务器 '{name}' 已删除")
            self._selected_id = None
            self._refresh_server_list()
            self._update_dashboard()
        except Exception as e:
            self._log(f"❌ 删除失败: {e}")

    # ── Actions ───────────────────────────────────────────────
    def _on_start(self):
        if self._selected_id is None: return
        active = self.active_worker
        if active and active.sid != self._selected_id:
            self._log(f"⚠ 正在停止当前连接 ({active.srv.get('name','?')})...")
            active.stop()
            if active.sid in self._workers:
                del self._workers[active.sid]
            self._refresh_server_list()
            self._update_dashboard()
            self._log("✅ 已停止前一个连接")
        sid = self._selected_id
        srv = get_server_by_id(sid)
        if not srv: return
        self._start_worker(sid, srv)

    def _start_worker(self, sid: int, srv: dict):
        self._log(f"🚀 正在连接 {srv['name']} ({srv['host']})...")
        self.start_btn.configure(state="disabled")
        if sid in self._workers:
            self._workers[sid].stop()
            del self._workers[sid]
        worker = ServerWorker(sid, srv, self._event_queue,
                              self.socks_port, self.http_port,
                              auto_reconnect=self.auto_reconnect)
        self._workers[sid] = worker
        worker.start()

    def _on_stop(self):
        w = self.active_worker
        if not w: return
        sid = w.sid
        w.stop()
        if sid in self._workers:
            del self._workers[sid]
        self._log(f"⏹ 已停止 {w.srv.get('name','?')}")
        self._refresh_server_list()
        self._update_dashboard()

    def _on_test(self):
        sid = self._selected_id
        if not sid: return
        srv = get_server_by_id(sid)
        if not srv: return
        self._log(f"🔍 正在测试 {srv['name']} 连通性...")
        self.test_btn.configure(state="disabled")
        def run():
            result = {}
            try:
                pwd = None
                if srv.get("password"):
                    try: pwd = get_decrypted_password(srv["password"])
                    except: pass
                result = test_connectivity(srv["host"], srv["port"], srv["username"],
                                            password=pwd, key_filename=srv.get("key_file"))
            except Exception as e:
                result["error"] = str(e)
            self._event_queue.put({"type":"test_result","sid":sid,"result":result})
        threading.Thread(target=run, daemon=True).start()


    def _on_reset_traffic(self):
        # reset traffic for the ACTIVE server (dashboard shows it)
        sid = self.active_sid or self._selected_id
        if not sid: return
        new_time = reset_traffic(sid)
        w = self.active_worker
        if w and w._tracker:
            w._tracker.reset()
        self._log(f"🔄 流量已清零 ({new_time})")
        self._refresh_server_list()
        self._update_dashboard()

    # ── Failover ──────────────────────────────────────────────
    def _try_failover(self, failed_sid: int):
        if not self.failover_enabled: return
        if self._fail_counts.get(failed_sid,0) < FAILOVER_THRESHOLD: return
        self._log(f"🔄 故障切换: 已连续失败 {FAILOVER_THRESHOLD} 次，寻找备用服务器...")
        candidates = [s for s in get_all_servers() if s["id"] != failed_sid]
        if not candidates:
            self._log("❌ 故障切换失败: 没有备用服务器")
            return
        self._fail_counts[failed_sid] = 0
        target = candidates[0]
        self._log(f"🔄 切换到: {target['name']} ({target['host']})")
        if failed_sid in self._workers:
            self._workers[failed_sid].stop()
            del self._workers[failed_sid]
        self._selected_id = target["id"]
        self._refresh_server_list()
        self._start_worker(target["id"], target)

    # ── Helpers ───────────────────────────────────────────────
    def _show_test_result(self, sid: int, result: dict):
        name = ""
        try:
            s = get_server_by_id(sid)
            name = s["name"] if s else str(sid)
        except Exception: pass
        if result.get("error"):
            msg = f"测试失败: {result['error']}"
            self._log(f"❌ [{name}] {msg}")
            messagebox.showerror(f"测试结果 - {name}", msg)
        elif result.get("exec"):
            msg = f"连通性测试通过 ({result.get('elapsed',0):.1f}s)"
            self._log(f"✅ [{name}] {msg}")
            messagebox.showinfo(f"测试结果 - {name}", msg)
        else:
            msg = "部分测试未通过"
            self._log(f"⚠ [{name}] {msg}")
            messagebox.showwarning(f"测试结果 - {name}", msg)

    def _log(self, msg: str, to_file: bool = True):
        """Write msg to UI log. If to_file, also write to log file."""
        ts = time.strftime("%H:%M:%S")
        self._log_lines.append(f"[{ts}] {msg}")
        self._refresh_log()
        if to_file:
            file_logger.info(msg)

    def _set_log_filter(self, val: str):
        self.log_filter_var.set(val)
        self._refresh_log()

    def _refresh_log(self):
        """Rebuild log display based on current filter."""
        fv = self.log_filter_var.get()
        search = self.log_search_var.get().lower() if hasattr(self, 'log_search_var') else ""
        self.log_text.configure(state="normal")
        self.log_text.delete("1.0", "end")
        for line in self._log_lines:
            if fv == "error":
                if "❌" not in line and "⚠" not in line:
                    continue
            elif fv == "socks5":
                if "SOCKS5" not in line:
                    continue
            elif fv == "http":
                if "HTTP" not in line:
                    continue
            if search and search not in line.lower():
                continue
            self.log_text.insert("end", line + "\n")
        self.log_text.configure(state="disabled")
        if self.log_autoscroll_var.get():
            self.log_text.see("end")

    def _show_log_menu(self, event):
        """Show right-click context menu for log copy."""
        menu = tk.Menu(self, tearoff=0)
        menu.add_command(label="复制选中", command=self._copy_log_selection)
        menu.add_command(label="复制全部", command=lambda: self._copy_all_log())
        menu.add_separator()
        menu.add_command(label="清空日志", command=self._clear_log)
        menu.tk_popup(event.x_root, event.y_root)

    def _copy_log_selection(self):
        try:
            self.log_text.clipboard_clear()
            selected = self.log_text.get("sel.first", "sel.last")
            if selected:
                self.log_text.clipboard_append(selected)
        except Exception:
            pass

    def _copy_all_log(self):
        self.log_text.clipboard_clear()
        self.log_text.clipboard_append("\n".join(self._log_lines))

    def _clear_log(self):
        self._log_lines.clear()
        self._refresh_log()

    def _copy_ports(self):
        port_str = f"SOCKS5:{self.socks_port} HTTP:{self.http_port}"
        self.clipboard_clear()
        self.clipboard_append(port_str)
        self._log(f"📋 已复制: {port_str}")

    def _update_status_bar(self):
        parts = []
        w = self.active_worker
        if w:
            srv = get_server_by_id(w.sid)
            parts.append(f"🟢 {srv['name'] if srv else '?'}")
        else:
            parts.append("🔴 离线")
        # ports as clickable
        port_text = f"SOCKS5:{self.socks_port}  HTTP:{self.http_port}"
        self.status_bar.configure(text="  |  ".join(parts + [port_text, f"🔄 重连 {'✅' if self.auto_reconnect else '❌'}", f"🔀 切换 {'✅' if self.failover_enabled else '❌'}", f"服务器:{len(self._server_cards)}"]))
        # bind click to copy ports
        self.status_bar.unbind("<Button-1>")
        self.status_bar.bind("<Button-1>", lambda e: self._copy_ports())

    def on_close(self):
        for w in list(self._workers.values()):
            w.stop()
        if self._poll_job:
            self.after_cancel(self._poll_job)
        self._log(f"SSHProxy v{APP_VERSION} 退出")
        # Flush file logger
        for h in file_logger.handlers[:]:
            h.flush()
            h.close()
        self.destroy()


# ── ServerWorker (unchanged logic, uses self.srv) ──────────────────
class ServerWorker:
    def __init__(self, sid, srv, event_q, socks_port, http_port, auto_reconnect=False):
        self.sid = sid
        self.srv = srv
        self.event_q = event_q
        self.socks_port = socks_port
        self.http_port = http_port
        self.auto_reconnect = auto_reconnect
        self._thread = None
        self._running = False
        self._socks_server = None
        self._http_server = None
        self._ssh = None
        self._tracker = None
        self._reconnect_delay = 3

    @property
    def is_running(self) -> bool:
        return self._running

    @property
    def is_connected(self) -> bool:
        """Return True if SSH connection is actually established and proxy is running."""
        if not self._running or not self._ssh:
            return False
        return self._ssh.is_connected() and self._socks_server is not None

    def start(self):
        self._running = True
        self._reconnect_delay = 3
        self._thread = threading.Thread(target=self._run, daemon=True, name=f"Worker-{self.sid}")
        self._thread.start()

    def stop(self):
        self._running = False
        self.auto_reconnect = False
        self._stop_proxy()

    def _stop_proxy(self):
        for srv in (self._http_server, self._socks_server, self._ssh):
            if srv:
                try: srv.stop()
                except: pass
        self._http_server = self._socks_server = self._ssh = None

    def _run(self):
        while self._running:
            if not self._try_connect():
                self.event_q.put({"type":"connect_failed","sid":self.sid})
                if not self._running or not self.auto_reconnect: break
                self._log(f"⏳ {self._reconnect_delay}s 后重连...")
                for _ in range(self._reconnect_delay):
                    if not self._running: break
                    time.sleep(1)
                if self._running:
                    self._reconnect_delay = min(60, self._reconnect_delay*2)
                continue
            self._reconnect_delay = 3
            self._enter_main_loop()
            if not self._running: break
            if self.auto_reconnect:
                self._log(f"🔌 断开，{self._reconnect_delay}s 后重连...")
                self.event_q.put({"type":"status","sid":self.sid,"status":"重连中..."})
                self._stop_proxy()
                for _ in range(self._reconnect_delay):
                    if not self._running: break
                    time.sleep(1)
                if self._running:
                    self._reconnect_delay = min(60, self._reconnect_delay*2)
            else:
                break
        if self._tracker:
            du, dd = self._tracker.flush_delta()
            if du>0 or dd>0:
                try: update_traffic(self.sid, du, dd)
                except: pass
        self._running = False
        self.event_q.put({"type":"worker_stopped","sid":self.sid,"reconnect":self.auto_reconnect})

    def _try_connect(self) -> bool:
        try:
            self._log(f"正在连接 {self.srv['name']} ({self.srv['host']})...")
            self.event_q.put({"type":"status","sid":self.sid,"status":"连接中..."})
            pwd = None
            if self.srv.get("password"):
                try: pwd = get_decrypted_password(self.srv["password"])
                except: pass

            # TCP reachability pre-check before attempting SSH handshake
            # This avoids wasting 20s on unreachable hosts
            tcp_ok = False
            try:
                test_sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                test_sock.settimeout(5)
                test_sock.connect((self.srv["host"], self.srv["port"]))
                test_sock.close()
                tcp_ok = True
            except Exception:
                self._log(f"⚠ TCP不可达: {self.srv['host']}:{self.srv['port']}，跳过SSH握手")
            if not tcp_ok:
                self.event_q.put({"type":"status","sid":self.sid,"status":"TCP不可达"})
                return False

            self._ssh = SSHManager(self.srv["host"], self.srv["port"],
                                   self.srv["username"], password=pwd,
                                   key_filename=self.srv.get("key_file"))
            self._ssh.connect(timeout=20)  # 20s timeout for slow/unstable VPS
            transport = self._ssh.client.get_transport()
            if not transport:
                self._log("❌ 无法获取 SSH Transport")
                self._ssh.close(); self._ssh = None
                return False
            if self._tracker is None:
                self._tracker = TrafficTracker()
            else:
                self._tracker.reset()
            self._socks_server = SOCKS5Server(transport, listen_port=self.socks_port, tracker=self._tracker,
                                               access_log_callback=self._on_proxy_access)
            self._socks_server.start(listen_addr='0.0.0.0')
            self._log(f"✅ SOCKS5: 0.0.0.0:{self.socks_port}")
            try:
                self._http_server = HTTPProxyServer(transport, listen_port=self.http_port, tracker=self._tracker,
                                                    access_log_callback=self._on_proxy_access)
                self._http_server.start(listen_addr='0.0.0.0')
                self._log(f"✅ HTTP: 0.0.0.0:{self.http_port}")
            except Exception as e:
                self._log(f"⚠ HTTP 代理启动失败: {e}")
            self.event_q.put({"type":"proxy_ready","sid":self.sid,
                               "socks_port":self.socks_port,"http_port":self.http_port})
            self.event_q.put({"type":"status","sid":self.sid,"status":"在线"})
            return True
        except Exception as e:
            self._log(f"❌ 连接异常: {e}")
            self.event_q.put({"type":"status","sid":self.sid,"status":"错误"})
            return False

    def _enter_main_loop(self):
        last_emit = 0; last_flush = 0; last_health_check = 0
        HEALTH_INTERVAL = 30  # check every 30 seconds (conservative — heartbeat does the real work)
        while self._running:
            time.sleep(0.5)
            now = time.time()

            # ── Health check: passive verification, NOT the reconnect trigger ──
            if now - last_health_check >= HEALTH_INTERVAL:
                last_health_check = now
                alive = False
                if self._ssh:
                    alive = self._ssh.check_alive(timeout=3.0)

                # Traffic activity: if there was recent traffic, connection is definitely alive
                recent_traffic = False
                if self._tracker:
                    st = self._tracker.get_stats()
                    if st.get("upload_speed", 0) > 0 or st.get("download_speed", 0) > 0:
                        recent_traffic = True

                # Log status without triggering reconnect
                if not alive and not recent_traffic:
                    self._log(f"⚠ 心跳缺失 ({self._ssh.heartbeat_fail_count}/5) — 等待心跳线程确认")
                elif self._ssh and self._ssh.heartbeat_fail_count > 0:
                    self._log(f"✅ 心跳恢复 ({self._ssh.heartbeat_fail_count}次失败已清除)")

            # ── Reconnect trigger: heartbeat thread declares connection dead ──
            if self._ssh and self._ssh.heartbeat_failed:
                self._log("⚠ 心跳线程检测到连接已断开，开始重连")
                self.event_q.put({"type":"status","sid":self.sid,"status":"重连中..."})
                # Close transport to avoid hanging; _run() will call _stop_proxy() next
                try:
                    t = self._ssh.client.get_transport()
                    if t: t.close()
                except: pass
                break
            now = time.time()
            if now - last_emit >= 1.0:
                last_emit = now
                st = self._tracker.get_stats() if self._tracker else {}
                self.event_q.put({
                    "type":"traffic","sid":self.sid,
                    "up_speed":format_speed(st.get("upload_speed",0)),
                    "down_speed":format_speed(st.get("download_speed",0)),
                    "up_total":format_bytes(st.get("upload_bytes",0)),
                    "down_total":format_bytes(st.get("download_bytes",0)),
                    "conn_count":st.get("conn_count",0),
                    "total_conns":st.get("total_conns",0),
                })
            if now - last_flush >= 5.0:
                last_flush = now
                if self._tracker:
                    du, dd = self._tracker.flush_delta()
                    if du>0 or dd>0:
                        try: update_traffic(self.sid, du, dd)
                        except: pass
        self._log(f"正在停止 {self.srv['name']}...")

    def _log(self, msg):
        self.event_q.put({"type":"log","msg":msg})

    def _on_proxy_access(self, dest_addr, dest_port, proxy_type, url=None):
        """Callback from proxy servers when a new connection is made."""
        self.event_q.put({"type":"proxy_access","sid":self.sid,
                          "dest_addr":dest_addr,"dest_port":dest_port,
                          "proxy_type":proxy_type,"url":url})


if __name__ == "__main__":
    app = SSHProxyApp()
    app.protocol("WM_DELETE_WINDOW", app.on_close)
    app.mainloop()
