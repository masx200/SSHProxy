"""
SOCKS5 and HTTP proxy servers that forward traffic through SSH direct-tcpip channel.

Architecture:
  Applications → SOCKS5/HTTP Proxy (local) → SSH direct-tcpip → VPS → Internet

VPS side: NOTHING to install. SSH server natively supports direct-tcpip forwarding.
"""
import threading
import socket
import struct
import select
import time

# TCP tuning constants
BRIDGE_RECV_SIZE = 65536  # 64KB recv buffer (was 32KB)
BRIDGE_SEND_SIZE = 65536  # 64KB send buffer
BRIDGE_TIMEOUT = 300      # 5 min bridge timeout


# ============================================================
# Connection-level traffic tracker
# ============================================================
class TrafficTracker:
    """Thread-safe traffic statistics tracker for proxy connections.
    Supports resetting counters (for per-device traffic clear)."""

    def __init__(self):
        self._lock = threading.Lock()
        # Cumulative totals (since last reset)
        self._upload_bytes = 0
        self._download_bytes = 0
        # Speed calculation snapshots
        self._last_upload_bytes = 0
        self._last_download_bytes = 0
        self._last_time = time.time()
        self._upload_speed = 0.0
        self._download_speed = 0.0
        # Connection tracking
        self._conn_count = 0
        self._total_conns = 0
        # Delta since last DB flush (for periodic DB updates)
        self._delta_upload = 0
        self._delta_download = 0

    def add_upload(self, n: int):
        with self._lock:
            self._upload_bytes += n
            self._delta_upload += n

    def add_download(self, n: int):
        with self._lock:
            self._download_bytes += n
            self._delta_download += n

    def conn_opened(self):
        with self._lock:
            self._conn_count += 1
            self._total_conns += 1

    def conn_closed(self):
        with self._lock:
            self._conn_count = max(0, self._conn_count - 1)

    def reset(self):
        """Reset all counters (traffic clear)."""
        with self._lock:
            self._upload_bytes = 0
            self._download_bytes = 0
            self._last_upload_bytes = 0
            self._last_download_bytes = 0
            self._upload_speed = 0.0
            self._download_speed = 0.0
            self._conn_count = 0
            self._total_conns = 0
            self._delta_upload = 0
            self._delta_download = 0
            self._last_time = time.time()

    def flush_delta(self) -> tuple:
        """Return and reset the delta counters for DB flush."""
        with self._lock:
            du = self._delta_upload
            dd = self._delta_download
            self._delta_upload = 0
            self._delta_download = 0
            return (du, dd)

    def get_stats(self) -> dict:
        """Return current stats with speed calculation. Call periodically (~1s)."""
        with self._lock:
            now = time.time()
            dt = now - self._last_time
            if dt > 0:
                self._upload_speed = max(0, (self._upload_bytes - self._last_upload_bytes) / dt)
                self._download_speed = max(0, (self._download_bytes - self._last_download_bytes) / dt)
                self._last_upload_bytes = self._upload_bytes
                self._last_download_bytes = self._download_bytes
                self._last_time = now
            return {
                "upload_bytes": self._upload_bytes,
                "download_bytes": self._download_bytes,
                "upload_speed": self._upload_speed,
                "download_speed": self._download_speed,
                "conn_count": self._conn_count,
                "total_conns": self._total_conns,
            }


# ============================================================
# Bidirectional bridge (shared by SOCKS5 and HTTP)
# ============================================================
def _bridge(sock, chan, tracker: TrafficTracker, direction: str = "socks5"):
    """Bridge data between a local socket and an SSH channel with traffic tracking.

    Optimizations:
    - TCP_NODELAY on sockets: disables Nagle algorithm, eliminates ~200ms batching delay
    - 64KB recv/send buffers: higher throughput per I/O call
    - Select-based multiplexing: efficient waiting without busy-polling
    - Traffic counters: accurate upload/download tracking per connection
    """
    done = threading.Event()

    # Ensure TCP_NODELAY on client socket for low-latency forwarding
    try:
        sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    except Exception:
        pass

    # Set socket send buffer size (SSH channel has its own flow control)
    try:
        sock.setsockopt(socket.SOL_SOCKET, socket.SO_SNDBUF, BRIDGE_SEND_SIZE)
    except Exception:
        pass

    def forward(src, dst, is_upload: bool):
        try:
            while not done.is_set():
                # Use select for efficient waiting (not busy-polling)
                readable, _, exceptional = select.select([src], [], [src], 1.0)
                if exceptional:
                    break
                if not readable:
                    continue
                if isinstance(src, socket.socket):
                    try:
                        data = src.recv(BRIDGE_RECV_SIZE)
                    except socket.timeout:
                        continue
                    except (ConnectionResetError, OSError, BrokenPipeError):
                        break
                else:
                    # SSH Channel — paramiko channel recv
                    if src.closed:
                        break
                    try:
                        data = src.recv(BRIDGE_RECV_SIZE)
                    except socket.timeout:
                        continue
                    except Exception:
                        break
                if not data:
                    break
                if isinstance(dst, socket.socket):
                    try:
                        dst.sendall(data)
                    except (BrokenPipeError, ConnectionResetError, OSError):
                        break
                else:
                    try:
                        dst.sendall(data)
                    except Exception:
                        break
                if is_upload:
                    tracker.add_upload(len(data))
                else:
                    tracker.add_download(len(data))
        except Exception:
            pass
        finally:
            done.set()

    t1 = threading.Thread(target=forward, args=(sock, chan, True), daemon=True)
    t2 = threading.Thread(target=forward, args=(chan, sock, False), daemon=True)
    t1.start()
    t2.start()
    done.wait(timeout=BRIDGE_TIMEOUT)
    done.set()


# ============================================================
# SOCKS5 Server
# ============================================================
class SOCKS5Server:
    """
    Lightweight SOCKS5 proxy server that forwards connections
    through SSH using paramiko's direct-tcpip channel.
    """

    def __init__(self, transport, listen_port: int = 1080, tracker: TrafficTracker = None,
                 access_log_callback=None):
        self.transport = transport
        self.listen_port = listen_port
        self.tracker = tracker or TrafficTracker()
        self.access_log_callback = access_log_callback
        self._server_sock = None
        self._running = False
        self._accept_thread = None
        self._connections = []

    @property
    def conn_count(self) -> int:
        return self.tracker.get_stats()["conn_count"]

    def start(self, listen_addr: str = '0.0.0.0'):
        self._server_sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self._server_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self._server_sock.bind((listen_addr, self.listen_port))
        self._server_sock.listen(128)
        self._server_sock.settimeout(1.0)
        self._running = True
        self._accept_thread = threading.Thread(target=self._accept_loop, daemon=True, name="SOCKS5-Accept")
        self._accept_thread.start()

    def stop(self):
        self._running = False
        if self._server_sock:
            try:
                self._server_sock.close()
            except Exception:
                pass
        for conn_info in self._connections:
            for s in conn_info:
                try:
                    s.close()
                except Exception:
                    pass
        self._connections.clear()

    def _accept_loop(self):
        while self._running:
            try:
                client_sock, _ = self._server_sock.accept()
                # Enable TCP_NODELAY immediately for low-latency SOCKS5
                try:
                    client_sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                except Exception:
                    pass
                t = threading.Thread(target=self._handle_client, args=(client_sock,), daemon=True)
                t.start()
            except socket.timeout:
                continue
            except OSError:
                break

    def _handle_client(self, client_sock):
        chan = None
        try:
            greeting = self._recv_exact(client_sock, 2)
            if not greeting or greeting[0] != 0x05:
                client_sock.close()
                return

            nmethods = greeting[1]
            methods = self._recv_exact(client_sock, nmethods)
            if not methods:
                client_sock.close()
                return

            client_sock.sendall(b'\x05\x00')

            req_header = self._recv_exact(client_sock, 4)
            if not req_header or req_header[0] != 0x05:
                client_sock.close()
                return

            cmd = req_header[1]
            atyp = req_header[3]

            if cmd != 0x01:
                client_sock.sendall(b'\x05\x07\x00\x01' + b'\x00' * 6)
                client_sock.close()
                return

            if atyp == 0x01:
                addr_bytes = self._recv_exact(client_sock, 4)
                dest_addr = socket.inet_ntoa(addr_bytes)
            elif atyp == 0x03:
                domain_len = self._recv_exact(client_sock, 1)[0]
                dest_addr = self._recv_exact(client_sock, domain_len).decode('ascii')
            elif atyp == 0x04:
                addr_bytes = self._recv_exact(client_sock, 16)
                dest_addr = socket.inet_ntop(socket.AF_INET6, addr_bytes)
            else:
                client_sock.sendall(b'\x05\x08\x00\x01' + b'\x00' * 6)
                client_sock.close()
                return

            port_bytes = self._recv_exact(client_sock, 2)
            dest_port = struct.unpack('!H', port_bytes)[0]

            # Log access
            if self.access_log_callback:
                try:
                    self.access_log_callback(dest_addr, dest_port, "SOCKS5")
                except Exception:
                    pass

            try:
                chan = self.transport.open_channel(
                    "direct-tcpip",
                    (dest_addr, dest_port),
                    ('127.0.0.1', 0)
                )
            except Exception:
                client_sock.sendall(b'\x05\x05\x00\x01' + b'\x00' * 6)
                client_sock.close()
                return

            if chan is None:
                client_sock.sendall(b'\x05\x05\x00\x01' + b'\x00' * 6)
                client_sock.close()
                return

            client_sock.sendall(b'\x05\x00\x00\x01' + b'\x00' * 6)

            self.tracker.conn_opened()
            self._connections.append((client_sock, chan))

            _bridge(client_sock, chan, self.tracker, "socks5")

        except Exception:
            pass
        finally:
            self.tracker.conn_closed()
            try:
                self._connections.remove((client_sock, chan))
            except ValueError:
                pass
            for s in (client_sock, chan):
                try:
                    s.close()
                except Exception:
                    pass

    @staticmethod
    def _recv_exact(sock, n: int) -> bytes:
        data = b''
        while len(data) < n:
            chunk = sock.recv(n - len(data))
            if not chunk:
                return None
            data += chunk
        return data


# ============================================================
# HTTP CONNECT Proxy Server
# ============================================================
class HTTPProxyServer:
    """
    HTTP proxy server supporting CONNECT method (for HTTPS) and
    plain HTTP forwarding. Forwards through SSH direct-tcpip channel.
    """

    def __init__(self, transport, listen_port: int = 8080, tracker: TrafficTracker = None,
                 access_log_callback=None):
        self.transport = transport
        self.listen_port = listen_port
        self.tracker = tracker or TrafficTracker()
        self.access_log_callback = access_log_callback
        self._server_sock = None
        self._running = False
        self._accept_thread = None
        self._connections = []

    @property
    def conn_count(self) -> int:
        return self.tracker.get_stats()["conn_count"]

    def start(self, listen_addr: str = '0.0.0.0'):
        self._server_sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self._server_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self._server_sock.bind((listen_addr, self.listen_port))
        self._server_sock.listen(128)
        self._server_sock.settimeout(1.0)
        self._running = True
        self._accept_thread = threading.Thread(target=self._accept_loop, daemon=True, name="HTTP-Accept")
        self._accept_thread.start()

    def stop(self):
        self._running = False
        if self._server_sock:
            try:
                self._server_sock.close()
            except Exception:
                pass
        for conn_info in self._connections:
            for s in conn_info:
                try:
                    s.close()
                except Exception:
                    pass
        self._connections.clear()

    def _accept_loop(self):
        while self._running:
            try:
                client_sock, _ = self._server_sock.accept()
                # Enable TCP_NODELAY for low-latency HTTP
                try:
                    client_sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                except Exception:
                    pass
                client_sock.settimeout(30)
                t = threading.Thread(target=self._handle_client, args=(client_sock,), daemon=True)
                t.start()
            except socket.timeout:
                continue
            except OSError:
                break

    def _handle_client(self, client_sock):
        chan = None
        try:
            # Read the initial HTTP request
            request_data = b''
            while b'\r\n\r\n' not in request_data:
                chunk = client_sock.recv(4096)
                if not chunk:
                    client_sock.close()
                    return
                request_data += chunk
                if len(request_data) > 65536:
                    client_sock.close()
                    return

            # Parse the request line
            header_end = request_data.index(b'\r\n\r\n')
            header_part = request_data[:header_end].decode('latin-1')
            lines = header_part.split('\r\n')
            if not lines:
                client_sock.close()
                return

            request_line = lines[0]
            parts = request_line.split(' ')

            if len(parts) < 3:
                self._send_error(client_sock, 400, "Bad Request")
                return

            method = parts[0].upper()

            if method == 'CONNECT':
                # CONNECT host:port HTTP/1.x
                target = parts[1]
                if ':' in target:
                    dest_addr, port_str = target.rsplit(':', 1)
                    try:
                        dest_port = int(port_str)
                    except ValueError:
                        self._send_error(client_sock, 400, "Bad Request")
                        return
                else:
                    dest_addr = target
                    dest_port = 443

                # Log access
                if self.access_log_callback:
                    try:
                        self.access_log_callback(dest_addr, dest_port, "HTTP-CONNECT")
                    except Exception:
                        pass

                # Open SSH direct-tcpip channel
                try:
                    chan = self.transport.open_channel(
                        "direct-tcpip",
                        (dest_addr, dest_port),
                        ('127.0.0.1', 0)
                    )
                except Exception as e:
                    self._send_error(client_sock, 502, f"SSH channel failed: {e}")
                    return

                if chan is None:
                    self._send_error(client_sock, 502, "SSH channel refused")
                    return

                # Send 200 Connection Established
                client_sock.sendall(b'HTTP/1.1 200 Connection Established\r\n\r\n')
                client_sock.settimeout(300)

                self.tracker.conn_opened()
                self._connections.append((client_sock, chan))

                # Track any remaining data that was sent after headers
                _bridge(client_sock, chan, self.tracker, "http-connect")

            elif method in ('GET', 'POST', 'PUT', 'DELETE', 'PATCH', 'HEAD', 'OPTIONS'):
                # Plain HTTP forwarding
                url = parts[1]
                # Parse http://host:port/path
                if not url.startswith('http://') and not url.startswith('https://'):
                    self._send_error(client_sock, 400, "Bad Request - only absolute URLs supported")
                    return

                from urllib.parse import urlparse
                parsed = urlparse(url)
                dest_addr = parsed.hostname
                dest_port = parsed.port or (443 if parsed.scheme == 'https' else 80)

                # Log access (with full URL for plain HTTP)
                if self.access_log_callback:
                    try:
                        self.access_log_callback(dest_addr, dest_port, f"HTTP-{method}", url=url)
                    except Exception:
                        pass

                try:
                    chan = self.transport.open_channel(
                        "direct-tcpip",
                        (dest_addr, dest_port),
                        ('127.0.0.1', 0)
                    )
                except Exception as e:
                    self._send_error(client_sock, 502, f"SSH channel failed: {e}")
                    return

                if chan is None:
                    self._send_error(client_sock, 502, "SSH channel refused")
                    return

                # Rebuild the request with absolute path
                path = parsed.path or '/'
                if parsed.query:
                    path += '?' + parsed.query
                new_request_line = f"{method} {path} {parts[2]}"

                # Forward headers, adding Host if missing
                headers = lines[1:]
                has_host = any(h.lower().startswith('host:') for h in headers)
                if not has_host:
                    host_val = parsed.hostname
                    if parsed.port and parsed.port not in (80, 443):
                        host_val += f':{parsed.port}'
                    headers.insert(0, f'Host: {host_val}')

                # Rebuild request
                rebuilt = f"{new_request_line}\r\n" + "\r\n".join(headers) + "\r\n\r\n"
                chan.sendall(rebuilt.encode('latin-1'))

                # Send any remaining body data
                body_start = header_end + 4
                remaining = request_data[body_start:]
                if remaining:
                    chan.sendall(remaining)

                client_sock.settimeout(300)

                self.tracker.conn_opened()
                self._connections.append((client_sock, chan))

                # Track initial upload for the request
                self.tracker.add_upload(len(rebuilt.encode('latin-1')) + len(remaining))

                _bridge(client_sock, chan, self.tracker, "http-plain")

            else:
                self._send_error(client_sock, 405, f"Method {method} not supported")

        except Exception:
            pass
        finally:
            self.tracker.conn_closed()
            try:
                self._connections.remove((client_sock, chan))
            except ValueError:
                pass
            for s in (client_sock, chan):
                try:
                    s.close()
                except Exception:
                    pass

    def _send_error(self, sock, code: int, message: str):
        try:
            body = f"HTTP/1.1 {code} {message}\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n{message}"
            sock.sendall(body.encode('utf-8'))
        except Exception:
            pass
        finally:
            try:
                sock.close()
            except Exception:
                pass
