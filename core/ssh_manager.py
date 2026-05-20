"""
SSH connection manager using Paramiko.
"""
import paramiko
import socket
import threading
import time
import queue
from typing import Optional, Callable


class SSHManager:
    """Manages SSH connection lifecycle with dedicated heartbeat thread."""

    def __init__(self, host: str, port: int, username: str, password: str = None, key_filename: str = None):
        self.host = host
        self.port = port
        self.username = username
        self.password = password
        self.key_filename = key_filename
        self.client: Optional[paramiko.SSHClient] = None
        self.transport = None
        self._connected = False
        self._lock = threading.Lock()

        # ── Heartbeat thread ──────────────────────────────────────
        # Independent from health-check: sends SSH keepalive to PREVENT disconnection,
        # not to DETECT it. This eliminates the false-positive reconnect problem.
        self._heartbeat_interval = 10   # seconds between keepalive packets
        self._heartbeat_timeout  = 12   # seconds to wait for VPS response (generous for high-latency)
        self._heartbeat_fail_max = 5    # consecutive failures before declaring dead (~50s grace period)
        self._heartbeat_thread: Optional[threading.Thread] = None
        self._heartbeat_stop = threading.Event()
        self._heartbeat_fail_count = 0  # consecutive keepalive failures

    def connect(self, timeout: float = 10.0) -> bool:
        """Establish SSH connection and start heartbeat thread."""
        try:
            self.client = paramiko.SSHClient()
            self.client.set_missing_host_key_policy(paramiko.AutoAddPolicy())

            connect_kwargs = {
                "hostname": self.host,
                "port": self.port,
                "username": self.username,
                "timeout": timeout,
                "banner_timeout": timeout,
                "auth_timeout": timeout,
            }
            if self.password:
                connect_kwargs["password"] = self.password
            if self.key_filename:
                connect_kwargs["key_filename"] = self.key_filename

            self.client.connect(**connect_kwargs)
            self._connected = True
            self.transport = self.client.get_transport()

            # Enable OS-level TCP KeepAlive on the underlying socket.
            # This is far more reliable than SSH-layer keepalives when the VPS
            # (often behind VPN/proxy) doesn't respond to SSH_MSG_IGNORE probes.
            try:
                sock = self.transport.sock
                if sock:
                    sock.setsockopt(socket.SOL_SOCKET, socket.SO_KEEPALIVE, 1)
                    # Windows: set keepalive interval to 15 seconds
                    if hasattr(socket, 'TCP_KEEPIDLE'):
                        sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_KEEPIDLE, 15)
                    if hasattr(socket, 'TCP_KEEPINTVL'):
                        sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_KEEPINTVL, 15)
                    if hasattr(socket, 'TCP_KEEPCNT'):
                        sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_KEEPCNT, 5)
            except Exception:
                pass  # Non-fatal: TCP keepalive is best-effort

            # Start dedicated heartbeat thread to keep connection alive
            self._start_heartbeat()

            return True
        except Exception as e:
            self._connected = False
            raise ConnectionError(f"SSH连接失败: {e}")

    def exec_command(self, cmd: str, timeout: float = 30.0) -> tuple:
        """Execute command and return (stdout_text, stderr_text)."""
        if not self._connected or not self.client:
            raise ConnectionError("未连接")
        stdin, stdout, stderr = self.client.exec_command(cmd, timeout=timeout)
        out = stdout.read().decode("utf-8", errors="replace")
        err = stderr.read().decode("utf-8", errors="replace")
        return out, err

    def invoke_shell(self):
        """Get an interactive shell channel for TUN operations."""
        if not self._connected or not self.client:
            raise ConnectionError("未连接")
        return self.client.invoke_shell()

    def close(self):
        with self._lock:
            self._connected = False
            self._stop_heartbeat_unlocked()
            if self.client:
                try:
                    self.client.close()
                except Exception:
                    pass
            self.client = None

    def is_connected(self) -> bool:
        return self._connected and self.client is not None

    def check_alive(self, timeout: float = 3.0) -> bool:
        """Passive health check: verify SSH transport is active.
        Uses only transport.is_active() — never touches the raw socket
        (paramiko owns it; direct recv/peek causes race conditions)."""
        try:
            if not self._connected or not self.client:
                return False
            transport = self.client.get_transport()
            return bool(transport and transport.is_active())
        except Exception:
            return False

    # ── Heartbeat thread ─────────────────────────────────────────

    def _start_heartbeat(self):
        """Launch the background heartbeat thread. Idempotent."""
        self._stop_heartbeat()
        self._heartbeat_stop.clear()
        self._heartbeat_fail_count = 0
        t = threading.Thread(target=self._heartbeat_loop, name="ssh-heartbeat", daemon=True)
        t.start()
        self._heartbeat_thread = t

    def _stop_heartbeat(self):
        self._heartbeat_stop.set()
        t = self._heartbeat_thread
        if t:
            t.join(timeout=2)
            self._heartbeat_thread = None

    def _stop_heartbeat_unlocked(self):
        """Stop heartbeat without acquiring lock (called from close() which holds it)."""
        self._heartbeat_stop.set()
        t = self._heartbeat_thread
        if t:
            t.join(timeout=2)
            self._heartbeat_thread = None

    def _heartbeat_loop(self):
        """Background thread: keeps SSH connection alive by sending periodic keepalive packets.

        Design principles (v2.1.16):
        - NEVER touch transport.sock directly — paramiko owns that socket.
        - Use transport.is_active() as the ONLY liveness detector.
        - send_ignore() is fire-and-forget: it keeps the VPS from timing out.
          We do NOT care if it times out — VPS behind VPN/NAT often drops probe responses.
        - Only count genuine fatal exceptions (EOFError, ConnectionReset, BrokenPipe) as failures.
        - socket.timeout from send_ignore is completely ignored (not an error, just slow VPS).
        - Consecutive fatal failures >= fail_max → declare dead and let reconnect take over.
        """
        while not self._heartbeat_stop.wait(self._heartbeat_interval):
            if not self._connected:
                break

            # ── Check SSH transport liveness ────────────────────────
            # transport.is_active() is the authoritative check — no socket.peek needed.
            transport = None
            try:
                transport = self.client.get_transport()
            except Exception:
                self._heartbeat_fail_count += 1
                if self._heartbeat_fail_count >= self._heartbeat_fail_max:
                    self._declare_dead()
                    break
                continue

            if not transport or not transport.is_active():
                # Transport layer reports dead — this is a real failure
                self._heartbeat_fail_count += 1
                if self._heartbeat_fail_count >= self._heartbeat_fail_max:
                    self._declare_dead()
                    break
                continue

            # ── Send keepalive packet (fire-and-forget) ──────────────
            # Purpose: prevent VPS idle timeout, NOT to verify liveness.
            # socket.timeout = VPS/VPN dropped the probe → completely normal, ignore it.
            # Fatal exceptions = connection really died → count as failure.
            try:
                transport.send_ignore(bytes=32, max_time=self._heartbeat_timeout)
                # Successful round-trip — reset failure counter
                self._heartbeat_fail_count = 0
            except socket.timeout:
                # VPS/VPN swallowed the probe packet. Connection is fine.
                # Reset failures since transport.is_active() passed above.
                self._heartbeat_fail_count = 0
            except (EOFError, ConnectionResetError, BrokenPipeError, OSError) as e:
                # Genuine fatal connection error
                self._heartbeat_fail_count += 1
                if self._heartbeat_fail_count >= self._heartbeat_fail_max:
                    self._declare_dead()
                    break
            except Exception:
                # Unknown exception — be conservative, don't count it
                # (could be a paramiko internal state error during reconnect)
                pass

    def _declare_dead(self):
        """Mark connection as dead so the main loop triggers reconnect."""
        with self._lock:
            self._connected = False
            try:
                if self.client:
                    self.client.close()
            except Exception:
                pass

    @property
    def heartbeat_failed(self) -> bool:
        """True if heartbeat has exceeded failure threshold (connection is dead)."""
        return self._heartbeat_fail_count >= self._heartbeat_fail_max

    @property
    def heartbeat_fail_count(self) -> int:
        return self._heartbeat_fail_count

    def reset_heartbeat_fail(self):
        """Reset heartbeat failure counter (called after successful reconnect)."""
        self._heartbeat_fail_count = 0


def test_connectivity(host: str, port: int, username: str, password: str = None,
                     key_filename: str = None, timeout: float = 10.0) -> dict:
    """
    Test connectivity to a server.
    Returns dict with step results: dns, tcp, ssh, exec, elapsed.
    """
    result = {"dns": False, "tcp": False, "ssh": False, "exec": False, "elapsed": 0.0, "error": None}
    t0 = time.time()

    # DNS
    try:
        socket.gethostbyname(host)
        result["dns"] = True
    except Exception as e:
        result["error"] = f"DNS解析失败: {e}"
        result["elapsed"] = time.time() - t0
        return result

    # TCP
    try:
        sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        sock.settimeout(timeout)
        sock.connect((host, port))
        sock.close()
        result["tcp"] = True
    except Exception as e:
        result["error"] = f"TCP连接失败: {e}"
        result["elapsed"] = time.time() - t0
        return result

    # SSH
    try:
        mgr = SSHManager(host, port, username, password, key_filename)
        mgr.connect(timeout=timeout)
        result["ssh"] = True

        # exec test
        out, err = mgr.exec_command("echo OK", timeout=5.0)
        if "OK" in out:
            result["exec"] = True
        mgr.close()
    except Exception as e:
        result["error"] = f"SSH认证/执行失败: {e}"
        result["elapsed"] = time.time() - t0
        return result

    result["elapsed"] = time.time() - t0
    return result