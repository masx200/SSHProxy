import { cn } from "@/lib/utils";
import type { ProxyWorkerState } from "@/lib/constants";

interface ConnectionStatusProps {
  state: ProxyWorkerState;
}

const stateConfig: Record<ProxyWorkerState, { color: string; label: string; pulse: boolean }> = {
  Disconnected: { color: "bg-zinc-500", label: "已断开", pulse: false },
  Connecting: { color: "bg-yellow-500", label: "连接中", pulse: true },
  Connected: { color: "bg-green-500", label: "已连接", pulse: true },
  Reconnecting: { color: "bg-orange-500", label: "重连中", pulse: true },
};

export function ConnectionStatus({ state }: ConnectionStatusProps) {
  const config = stateConfig[state];

  return (
    <div className="flex items-center gap-2">
      <div className="relative">
        <div className={cn("h-2.5 w-2.5 rounded-full", config.color)} />
        {config.pulse && (
          <div
            className={cn(
              "absolute inset-0 h-2.5 w-2.5 rounded-full animate-pulse-dot",
              config.color,
              "opacity-75"
            )}
          />
        )}
      </div>
      <span className="text-xs text-muted-foreground">{config.label}</span>
    </div>
  );
}
