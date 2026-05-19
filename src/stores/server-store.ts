import { create } from "zustand";
import type { ServerConfig, ProxyWorkerState, TrafficSnapshot } from "@/lib/constants";

interface ServerStore {
  servers: ServerConfig[];
  loading: boolean;
  error: string | null;
  setServers: (servers: ServerConfig[]) => void;
  setLoading: (loading: boolean) => void;
  setError: (error: string | null) => void;
  addServer: (server: ServerConfig) => void;
  updateServer: (id: number, server: ServerConfig) => void;
  removeServer: (id: number) => void;
}

export const useServerStore = create<ServerStore>((set) => ({
  servers: [],
  loading: false,
  error: null,
  setServers: (servers) => set({ servers }),
  setLoading: (loading) => set({ loading }),
  setError: (error) => set({ error }),
  addServer: (server) =>
    set((state) => ({ servers: [...state.servers, server] })),
  updateServer: (id, server) =>
    set((state) => ({
      servers: state.servers.map((s) => (s.id === id ? server : s)),
    })),
  removeServer: (id) =>
    set((state) => ({
      servers: state.servers.filter((s) => s.id !== id),
    })),
}));

interface ProxyStore {
  proxyStates: Record<number, ProxyWorkerState>;
  trafficData: Record<number, TrafficSnapshot>;
  setProxyState: (serverId: number, state: ProxyWorkerState) => void;
  setTraffic: (serverId: number, snapshot: TrafficSnapshot) => void;
  removeProxyState: (serverId: number) => void;
  clearAll: () => void;
}

export const useProxyStore = create<ProxyStore>((set) => ({
  proxyStates: {},
  trafficData: {},
  setProxyState: (serverId, state) =>
    set((s) => ({
      proxyStates: { ...s.proxyStates, [serverId]: state },
    })),
  setTraffic: (serverId, snapshot) =>
    set((s) => ({
      trafficData: { ...s.trafficData, [serverId]: snapshot },
    })),
  removeProxyState: (serverId) =>
    set((s) => {
      const { [serverId]: _, ...rest } = s.proxyStates;
      return { proxyStates: rest };
    }),
  clearAll: () => set({ proxyStates: {}, trafficData: {} }),
}));
