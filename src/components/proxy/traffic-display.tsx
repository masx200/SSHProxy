import { ArrowUp, ArrowDown } from "lucide-react";
import { formatSpeed } from "@/lib/utils";

interface TrafficDisplayProps {
  speedUp: number;
  speedDown: number;
  activeConnections: number;
}

export function TrafficDisplay({
  speedUp,
  speedDown,
  activeConnections,
}: TrafficDisplayProps) {
  return (
    <div className="flex items-center gap-4 text-xs">
      <span className="flex items-center gap-1 text-green-400">
        <ArrowUp className="h-3 w-3" />
        {formatSpeed(speedUp)}
      </span>
      <span className="flex items-center gap-1 text-blue-400">
        <ArrowDown className="h-3 w-3" />
        {formatSpeed(speedDown)}
      </span>
      <span className="text-muted-foreground">
        {activeConnections} 连接
      </span>
    </div>
  );
}
