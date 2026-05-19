import { useEffect } from "react";
import { useMutation } from "@tanstack/react-query";
import {
  startProxy,
  stopProxy,
  getAllProxyStates,
  onProxyStateChanged,
} from "@/lib/tauri";
import { useProxyStore } from "@/stores/proxy-store";
import type { ProxyWorkerState } from "@/lib/constants";

/** Start a proxy connection for a server. */
export function useStartProxy() {
  return useMutation({
    mutationFn: startProxy,
    onError: (error) => {
      console.error("[useStartProxy] Failed to start proxy:", error);
    },
    onSuccess: () => {
      console.log("[useStartProxy] Proxy started successfully");
    },
  });
}

/** Stop a proxy connection for a server. */
export function useStopProxy() {
  return useMutation({
    mutationFn: stopProxy,
    onError: (error) => {
      console.error("[useStopProxy] Failed to stop proxy:", error);
    },
  });
}

/** Fetch all proxy states. */
export function useAllProxyStates() {
  const setProxyState = useProxyStore((s) => s.setProxyState);
  return async () => {
    const states = await getAllProxyStates();
    for (const [id, state] of Object.entries(states)) {
      setProxyState(Number(id), state as ProxyWorkerState);
    }
    return states;
  };
}

/** Subscribe to proxy state change events. */
export function useProxyStateListener() {
  const setProxyState = useProxyStore((s) => s.setProxyState);

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    (async () => {
      unlisten = await onProxyStateChanged((payload) => {
        setProxyState(payload.server_id, payload.state);
      });
    })();

    return () => {
      unlisten?.();
    };
  }, [setProxyState]);
}
