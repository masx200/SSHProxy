import { useEffect } from "react";
import { onProxyTraffic } from "@/lib/tauri";
import { useProxyStore } from "@/stores/proxy-store";

/** Subscribe to traffic update events. */
export function useTrafficListener() {
  const setTraffic = useProxyStore((s) => s.setTraffic);

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    (async () => {
      unlisten = await onProxyTraffic((payload) => {
        setTraffic(payload.server_id, payload.snapshot);
      });
    })();

    return () => {
      unlisten?.();
    };
  }, [setTraffic]);
}
