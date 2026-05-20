"""
Server edit/add dialog using CustomTkinter.
"""
import re
import customtkinter as ctk


class ServerEditDialog(ctk.CTkToplevel):
    """Modal dialog for adding/editing a server."""

    def __init__(self, parent, server_data: dict = None, on_save=None):
        super().__init__(parent)
        self.server_data = server_data or {}
        self.on_save = on_save
        self.result = None

        self.title("添加服务器" if server_data is None else "编辑服务器")
        self.geometry("480x420")
        self.resizable(False, False)
        self.transient(parent)
        self.grab_set()

        # Center on parent
        self.update_idletasks()
        px = parent.winfo_x() + (parent.winfo_width() // 2) - (self.winfo_width() // 2)
        py = parent.winfo_y() + (parent.winfo_height() // 2) - (self.winfo_height() // 2)
        self.geometry(f"+{px}+{py}")

        self._build_ui()

        if server_data:
            self._load_data()
        else:
            self._try_clipboard_fill()

    def _build_ui(self):
        self.columnconfigure(0, weight=0, pad=0)
        self.columnconfigure(1, weight=1, pad=0)

        PAD = 12
        ROW = 0

        # Name
        ctk.CTkLabel(self, text="名称:", font=("Segoe UI", 12)).grid(row=ROW, column=0, sticky="e", padx=(PAD, 4), pady=(PAD, 4))
        self.name_entry = ctk.CTkEntry(self, placeholder_text="例如: 北京 VPS 1")
        self.name_entry.grid(row=ROW, column=1, sticky="ew", padx=(4, PAD), pady=(PAD, 4))
        ROW += 1

        # Host
        ctk.CTkLabel(self, text="主机地址:", font=("Segoe UI", 12)).grid(row=ROW, column=0, sticky="e", padx=(PAD, 4), pady=(4))
        self.host_entry = ctk.CTkEntry(self, placeholder_text="例如: 123.45.67.89 或 vps.example.com")
        self.host_entry.grid(row=ROW, column=1, sticky="ew", padx=(4, PAD), pady=(4))
        ROW += 1

        # Port
        ctk.CTkLabel(self, text="端口:", font=("Segoe UI", 12)).grid(row=ROW, column=0, sticky="e", padx=(PAD, 4), pady=(4))
        self.port_entry = ctk.CTkEntry(self, placeholder_text="22")
        self.port_entry.grid(row=ROW, column=1, sticky="ew", padx=(4, PAD), pady=(4))
        ROW += 1

        # Username
        ctk.CTkLabel(self, text="用户名:", font=("Segoe UI", 12)).grid(row=ROW, column=0, sticky="e", padx=(PAD, 4), pady=(4))
        self.username_entry = ctk.CTkEntry(self, placeholder_text="root")
        self.username_entry.grid(row=ROW, column=1, sticky="ew", padx=(4, PAD), pady=(4))
        ROW += 1

        # Auth type
        ctk.CTkLabel(self, text="认证方式:", font=("Segoe UI", 12)).grid(row=ROW, column=0, sticky="e", padx=(PAD, 4), pady=(4))
        self.auth_var = ctk.StringVar(value="password")
        auth_frame = ctk.CTkFrame(self, fg_color="transparent")
        auth_frame.grid(row=ROW, column=1, sticky="w", padx=(4, PAD), pady=(4))
        ctk.CTkRadioButton(auth_frame, text="密码", variable=self.auth_var, value="password", command=self._on_auth_change).pack(side="left")
        ctk.CTkRadioButton(auth_frame, text="密钥文件", variable=self.auth_var, value="key", command=self._on_auth_change).pack(side="left", padx=(8, 0))
        ROW += 1

        # Password
        ctk.CTkLabel(self, text="密码:", font=("Segoe UI", 12)).grid(row=ROW, column=0, sticky="e", padx=(PAD, 4), pady=(4))
        pw_frame = ctk.CTkFrame(self, fg_color="transparent")
        pw_frame.grid(row=ROW, column=1, sticky="ew", padx=(4, PAD), pady=(4))
        pw_frame.columnconfigure(0, weight=1)
        self.password_entry = ctk.CTkEntry(pw_frame, show="*", placeholder_text="输入密码")
        self.password_entry.pack(side="left", fill="x", expand=True)
        self.toggle_btn = ctk.CTkButton(pw_frame, text="👁", width=36, command=self._toggle_password)
        self.toggle_btn.pack(side="left", padx=(4, 0))
        self.password_row = ROW

        # Key file
        self.key_row = ROW + 1
        ctk.CTkLabel(self, text="密钥文件:", font=("Segoe UI", 12)).grid(row=self.key_row, column=0, sticky="e", padx=(PAD, 4), pady=(4))
        key_frame = ctk.CTkFrame(self, fg_color="transparent")
        key_frame.grid(row=self.key_row, column=1, sticky="ew", padx=(4, PAD), pady=(4))
        key_frame.columnconfigure(0, weight=1)
        self.key_entry = ctk.CTkEntry(key_frame, placeholder_text="C:\\Users\\xxx\\.ssh\\id_rsa")
        self.key_entry.pack(side="left", fill="x", expand=True)
        self.browse_btn = ctk.CTkButton(key_frame, text="浏览...", width=70, command=self._browse_key)
        self.browse_btn.pack(side="left", padx=(4, 0))

        self.columnconfigure(1, weight=1)
        self.rowconfigure(max(ROW, self.key_row), weight=1)

        # Separator
        sep = ctk.CTkFrame(self, height=2, fg_color="#3C3C3C")
        sep.grid(row=max(ROW, self.key_row) + 1, column=0, columnspan=2, sticky="ew", padx=PAD, pady=(8, 0))

        # Buttons
        btn_row = max(ROW, self.key_row) + 2
        btn_frame = ctk.CTkFrame(self, fg_color="transparent")
        btn_frame.grid(row=btn_row, column=0, columnspan=2, padx=PAD, pady=PAD)
        btn_frame.columnconfigure(0, weight=1)
        btn_frame.columnconfigure(1, weight=1)
        ctk.CTkButton(btn_frame, text="取消", command=self._on_cancel, fg_color="#555", hover_color="#666",
                      width=100).grid(row=0, column=0, padx=(0, 8), sticky="e")
        ctk.CTkButton(btn_frame, text="保存", command=self._on_save, width=100).grid(row=0, column=1, padx=(8, 0), sticky="w")

        self._on_auth_change()  # init visibility

    def _load_data(self):
        self.name_entry.insert(0, self.server_data.get("name", ""))
        self.host_entry.insert(0, self.server_data.get("host", ""))
        self.port_entry.insert(0, str(self.server_data.get("port", 22)))
        self.username_entry.insert(0, self.server_data.get("username", ""))
        self.auth_var.set(self.server_data.get("auth_type", "password"))
        self._has_existing_password = bool(self.server_data.get("password"))
        self.password_entry.configure(placeholder_text="留空则保留原密码" if self._has_existing_password else "输入密码")
        self._on_auth_change()

    def _try_clipboard_fill(self):
        """Try to parse server info from clipboard and auto-fill fields."""
        try:
            text = self.clipboard_get()
        except Exception:
            return
        if not text or not text.strip():
            return
        # Parse format: 名称: xxx / 地址: xxx / 端口: xxx / 用户: xxx / 密码: xxx
        # Also support English keys: name/host/port/user/password
        mapping = {
            "名称": "name", "名字": "name", "name": "name",
            "地址": "host", "主机": "host", "主机地址": "host", "host": "host", "ip": "host",
            "端口": "port", "port": "port",
            "用户": "username", "用户名": "username", "user": "username", "username": "username",
            "密码": "password", "password": "password", "pass": "password",
        }
        parsed = {}
        for line in text.strip().splitlines():
            line = line.strip()
            if not line:
                continue
            # Match "key: value" or "key:value" or "key：value"
            m = re.match(r'(.+?)[\s]*[:：][\s]*(.+)', line)
            if not m:
                continue
            key = m.group(1).strip().lower()
            val = m.group(2).strip()
            field = mapping.get(key)
            if field:
                parsed[field] = val
        # Only fill if we got at least host
        if not parsed.get("host"):
            return
        if parsed.get("name"):
            self.name_entry.insert(0, parsed["name"])
        if parsed.get("host"):
            self.host_entry.insert(0, parsed["host"])
        if parsed.get("port"):
            self.port_entry.delete(0, "end")
            self.port_entry.insert(0, parsed["port"])
        if parsed.get("username"):
            self.username_entry.insert(0, parsed["username"])
        if parsed.get("password"):
            self.password_entry.insert(0, parsed["password"])
            self.auth_var.set("password")
            self._on_auth_change()

    def _on_auth_change(self):
        is_pwd = self.auth_var.get() == "password"
        pw_row = self.password_row
        kw_row = self.key_row
        if is_pwd:
            self.grid_rowconfigure(pw_row, minsize=48)
            self.grid_rowconfigure(kw_row, minsize=0)
        else:
            self.grid_rowconfigure(pw_row, minsize=0)
            self.grid_rowconfigure(kw_row, minsize=48)

    def _toggle_password(self):
        current = self.password_entry.cget("show")
        self.password_entry.configure(show="" if current == "*" else "*")

    def _browse_key(self):
        from tkinter import filedialog
        path = filedialog.askopenfilename(title="选择密钥文件", filetypes=[("所有文件", "*.*")])
        if path:
            self.key_entry.delete(0, "end")
            self.key_entry.insert(0, path)

    def _on_cancel(self):
        self.result = None
        self.destroy()

    def _on_save(self):
        name = self.name_entry.get().strip()
        host = self.host_entry.get().strip()
        port_str = self.port_entry.get().strip()
        username = self.username_entry.get().strip()
        auth_type = self.auth_var.get()

        if not name or not host or not username:
            self._show_error("请填写名称、主机地址和用户名。")
            return

        try:
            port = int(port_str) if port_str else 22
        except ValueError:
            self._show_error("端口必须是有效数字。")
            return

        password = None
        key_file = None
        if auth_type == "password":
            password = self.password_entry.get()
        else:
            key_file = self.key_entry.get().strip()

        password_changed = True
        if self.server_data and auth_type == "password":
            if not password:
                password_changed = False

        self.result = {
            "name": name,
            "host": host,
            "port": port,
            "username": username,
            "password": password,
            "password_changed": password_changed,
            "key_file": key_file,
            "auth_type": auth_type,
        }
        self.destroy()
        if self.on_save:
            self.on_save(self.result)

    def _show_error(self, msg):
        err = ctk.CTkLabel(self, text=msg, text_color="#E06C75", font=("Segoe UI", 11))
        err.grid(row=self.password_row + 2, column=0, columnspan=2, padx=12, pady=(0, 4))
        self.after(3000, err.destroy)
