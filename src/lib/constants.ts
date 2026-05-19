/** Default SOCKS5 proxy port. */
export const DEFAULT_SOCKS5_PORT = 10800;

/** Default HTTP CONNECT proxy port. */
export const DEFAULT_HTTP_PORT = 8080;

/** Proxy bind address — localhost only. */
export const PROXY_BIND_ADDR = "127.0.0.1";

/** Health check interval in seconds. */
export const DEFAULT_HEALTH_CHECK_INTERVAL_SECS = 30;

/** Consecutive failures before declaring connection dead. */
export const DEFAULT_CONSECUTIVE_FAILURE_THRESHOLD = 3;

/** Maximum reconnect backoff in seconds. */
export const DEFAULT_RECONNECT_MAX_BACKOFF_SECS = 60;

/** Reconnect base delay in seconds. */
export const RECONNECT_BASE_DELAY_SECS = 1;

/** Maximum log entries in memory buffer. */
export const MAX_LOG_ENTRIES = 10000;

/** Application version. */
export const APP_VERSION = "3.0.0";

/** Proxy worker states. */
export type ProxyWorkerState = "Disconnected" | "Connecting" | "Connected" | "Reconnecting";

/** Authentication type for SSH. */
export type AuthType = "Password" | "PrivateKey";

/** Log levels. */
export type LogLevel = "Trace" | "Debug" | "Info" | "Warn" | "Error";

/** Server configuration from the backend. */
export interface ServerConfig {
  id: number;
  name: string;
  host: string;
  port: number;
  username: string;
  password_encrypted: string | null;
  private_key_encrypted: string | null;
  private_key_passphrase_encrypted: string | null;
  auth_type: AuthType;
  socks5_port: number;
  http_port: number;
  group_order: number;
  group_name: string | null;
  created_at: string;
  updated_at: string;
}

/** Application settings. */
export interface AppSettings {
  default_socks5_port: number;
  default_http_port: number;
  auto_reconnect_enabled: boolean;
  health_check_interval_secs: number;
  consecutive_failure_threshold: number;
  reconnect_max_backoff_secs: number;
  active_traffic_exempt: boolean;
  failover_enabled: boolean;
  failover_threshold: number;
  log_level: LogLevel;
  auto_start: boolean;
  minimize_to_tray: boolean;
}

/** Traffic snapshot for a proxy worker. */
export interface TrafficSnapshot {
  bytes_per_sec_up: number;
  bytes_per_sec_down: number;
  total_bytes_up: number;
  total_bytes_down: number;
  session_bytes_up: number;
  session_bytes_down: number;
  active_connections: number;
}

/** Connectivity test result. */
export interface ConnectivityResult {
  dns_ok: boolean;
  tcp_ok: boolean;
  ssh_ok: boolean;
  command_ok: boolean;
  error_message: string | null;
  total_time_ms: number;
}

/** Log entry. */
export interface LogEntry {
  level: LogLevel;
  message: string;
  target: string;
  timestamp: string;
  server_id: number | null;
}

/** Proxy state changed event payload. */
export interface ProxyStateChangedPayload {
  server_id: number;
  state: ProxyWorkerState;
}

/** Proxy traffic event payload. */
export interface ProxyTrafficPayload {
  server_id: number;
  snapshot: TrafficSnapshot;
}

/** Proxy failover event payload. */
export interface ProxyFailoverPayload {
  from_id: number;
  to_id: number;
}
