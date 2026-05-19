import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { MoreVertical, Play, Square, Wifi, WifiOff, Globe, Zap } from "lucide-react";
import { ConnectionStatus } from "@/components/proxy/connection-status";
import { TrafficDisplay } from "@/components/proxy/traffic-display";
import type { ServerConfig } from "@/lib/constants";
import { useProxyStore } from "@/stores/proxy-store";

interface ServerCardProps {
  server: ServerConfig;
  onStart: (id: number) => void;
  onStop: (id: number) => void;
  onEdit: (id: number) => void;
  onDelete: (id: number) => void;
  onTestConnectivity: (id: number) => void;
}

export function ServerCard({
  server,
  onStart,
  onStop,
  onEdit,
  onDelete,
  onTestConnectivity,
}: ServerCardProps) {
  const proxyState = useProxyStore((s) => s.proxyStates[server.id]);
  const trafficData = useProxyStore((s) => s.trafficData[server.id]);
  const isConnected = proxyState === "Connected";
  const isConnecting = proxyState === "Connecting" || proxyState === "Reconnecting";

  return (
    <Card className="group transition-colors-fast hover:border-primary/30">
      <CardHeader className="pb-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-3">
            <ConnectionStatus state={proxyState ?? "Disconnected"} />
            <CardTitle className="text-sm font-medium">{server.name}</CardTitle>
          </div>
          <div className="flex items-center gap-2">
            {isConnected && (
              <Badge variant="secondary" className="text-[10px]">
                <Zap className="mr-1 h-3 w-3" />
                SOCKS5:{server.socks5_port}
              </Badge>
            )}
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button variant="ghost" size="icon" className="h-7 w-7">
                  <MoreVertical className="h-4 w-4" />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                {isConnected ? (
                  <DropdownMenuItem onClick={() => onStop(server.id)}>
                    <Square className="mr-2 h-4 w-4" />
                    断开
                  </DropdownMenuItem>
                ) : (
                  <DropdownMenuItem
                    onClick={() => onStart(server.id)}
                    disabled={isConnecting}
                  >
                    <Play className="mr-2 h-4 w-4" />
                    连接
                  </DropdownMenuItem>
                )}
                <DropdownMenuSeparator />
                <DropdownMenuItem onClick={() => onTestConnectivity(server.id)}>
                  <Globe className="mr-2 h-4 w-4" />
                  测试连通性
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => onEdit(server.id)}>
                  编辑
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem
                  onClick={() => onDelete(server.id)}
                  className="text-destructive focus:text-destructive"
                >
                  删除
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </div>
      </CardHeader>
      <CardContent>
        <div className="space-y-2">
          <div className="flex items-center gap-4 text-xs text-muted-foreground">
            <span className="flex items-center gap-1">
              {isConnected ? (
                <Wifi className="h-3 w-3 text-green-400" />
              ) : (
                <WifiOff className="h-3 w-3" />
              )}
              {server.host}:{server.port}
            </span>
            <span>用户: {server.username}</span>
          </div>
          {isConnected && trafficData && (
            <TrafficDisplay
              speedUp={trafficData.bytes_per_sec_up}
              speedDown={trafficData.bytes_per_sec_down}
              activeConnections={trafficData.active_connections}
            />
          )}
        </div>
      </CardContent>
    </Card>
  );
}
