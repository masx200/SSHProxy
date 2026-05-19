import { create } from "zustand";

interface ProxyStore {
  proxyStates: Record<number, import("@/lib/constants").ProxyWorkerState>;
  trafficData: Record<number, import("@/lib/constants").TrafficSnapshot>;
  setProxyState: (serverId: number, state: import("@/lib/constants").ProxyWorkerState) => void;
  setTraffic: (serverId: number, snapshot: import("@/lib/constants").TrafficSnapshot) => void;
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
      const { [serverId]: __, ...trafficRest } = s.trafficData;
      return { proxyStates: rest, trafficData: trafficRest };
    }),
  clearAll: () => set({ proxyStates: {}, trafficData: {} }),
}));
