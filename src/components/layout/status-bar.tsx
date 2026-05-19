import { Activity } from "lucide-react";
import { useProxyStore } from "@/stores/proxy-store";
import { formatSpeed } from "@/lib/utils";
import { APP_VERSION } from "@/lib/constants";

export function StatusBar() {
  const proxyStates = useProxyStore((s) => s.proxyStates);
  const trafficData = useProxyStore((s) => s.trafficData);

  // Calculate totals across all servers
  const connectedCount = Object.values(proxyStates).filter(
    (s) => s === "Connected"
  ).length;

  const totalSpeedUp = Object.values(trafficData).reduce(
    (sum, t) => sum + (t.bytes_per_sec_up || 0),
    0
  );
  const totalSpeedDown = Object.values(trafficData).reduce(
    (sum, t) => sum + (t.bytes_per_sec_down || 0),
    0
  );
  const totalActiveConnections = Object.values(trafficData).reduce(
    (sum, t) => sum + (t.active_connections || 0),
    0
  );

  return (
    <div className="flex h-7 items-center justify-between border-t border-border bg-card px-4">
      <div className="flex items-center gap-4 text-xs text-muted-foreground">
        <div className="flex items-center gap-1">
          <Activity className="h-3 w-3" />
          <span>{connectedCount} 连接</span>
        </div>
        <span>↑ {formatSpeed(totalSpeedUp)}</span>
        <span>↓ {formatSpeed(totalSpeedDown)}</span>
        <span>{totalActiveConnections} 活动连接</span>
      </div>
      <span className="text-[10px] text-muted-foreground">
        SSHProxy v{APP_VERSION}
      </span>
    </div>
  );
}
