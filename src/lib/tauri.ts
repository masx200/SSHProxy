import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// ============================================================
// Tauri Command invocations
// ============================================================

// ---- Server commands ----

export async function listServers() {
  return invoke<import("./constants").ServerConfig[]>("list_servers");
}

export async function getServer(id: number) {
  return invoke<import("./constants").ServerConfig>("get_server", { id });
}

export async function createServer(data: Omit<import("./constants").ServerConfig, "id" | "created_at" | "updated_at">) {
  return invoke<import("./constants").ServerConfig>("create_server", { data });
}

export async function updateServer(id: number, data: Partial<import("./constants").ServerConfig>) {
  return invoke<import("./constants").ServerConfig>("update_server", { id, data });
}

export async function deleteServer(id: number) {
  return invoke<void>("delete_server", { id });
}

// ---- Proxy commands ----

export async function startProxy(server_id: number) {
  return invoke<void>("start_proxy", { server_id });
}

export async function stopProxy(server_id: number) {
  return invoke<void>("stop_proxy", { server_id });
}

export async function stopAllProxies() {
  return invoke<void>("stop_all_proxies");
}

export async function getProxyState(server_id: number) {
  return invoke<import("./constants").ProxyWorkerState>("get_proxy_state", { server_id });
}

export async function getAllProxyStates() {
  return invoke<Record<number, import("./constants").ProxyWorkerState>>("get_all_proxy_states");
}

export async function getTraffic(server_id: number) {
  return invoke<import("./constants").TrafficSnapshot>("get_traffic", { server_id });
}

export async function failoverProxy(server_id: number) {
  return invoke<void>("failover_proxy", { server_id });
}

// ---- Settings commands ----

export async function getSettings() {
  return invoke<import("./constants").AppSettings>("get_settings");
}

export async function saveSettings(settings: import("./constants").AppSettings) {
  return invoke<void>("save_settings", { settings });
}

// ---- Connectivity commands ----

export async function testConnectivity(server_id: number) {
  return invoke<import("./constants").ConnectivityResult>("test_connectivity", { server_id });
}

// ============================================================
// Tauri Event listeners
// ============================================================

export async function onProxyStateChanged(
  handler: (payload: import("./constants").ProxyStateChangedPayload) => void,
): Promise<UnlistenFn> {
  return listen<import("./constants").ProxyStateChangedPayload>("proxy:state_changed", (event) => {
    handler(event.payload);
  });
}

export async function onProxyTraffic(
  handler: (payload: import("./constants").ProxyTrafficPayload) => void,
): Promise<UnlistenFn> {
  return listen<import("./constants").ProxyTrafficPayload>("proxy:traffic", (event) => {
    handler(event.payload);
  });
}

export async function onProxyFailover(
  handler: (payload: import("./constants").ProxyFailoverPayload) => void,
): Promise<UnlistenFn> {
  return listen<import("./constants").ProxyFailoverPayload>("proxy:failover", (event) => {
    handler(event.payload);
  });
}

export async function onLogNew(
  handler: (entry: import("./constants").LogEntry) => void,
): Promise<UnlistenFn> {
  return listen<import("./constants").LogEntry>("log:new", (event) => {
    handler(event.payload);
  });
}
