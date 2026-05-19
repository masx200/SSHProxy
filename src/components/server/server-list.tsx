import { ServerCard } from "./server-card";
import { ScrollArea } from "@/components/ui/scroll-area";
import type { ServerConfig } from "@/lib/constants";

interface ServerListProps {
  servers: ServerConfig[];
  onStart: (id: number) => void;
  onStop: (id: number) => void;
  onEdit: (id: number) => void;
  onDelete: (id: number) => void;
  onTestConnectivity: (id: number) => void;
}

export function ServerList({
  servers,
  onStart,
  onStop,
  onEdit,
  onDelete,
  onTestConnectivity,
}: ServerListProps) {
  if (servers.length === 0) {
    return (
      <div className="flex h-64 items-center justify-center text-muted-foreground">
        <p>暂无服务器配置，点击"添加服务器"开始</p>
      </div>
    );
  }

  // Group servers by group_name
  const grouped = new Map<string, ServerConfig[]>();
  for (const server of servers) {
    const group = server.group_name || "默认";
    if (!grouped.has(group)) {
      grouped.set(group, []);
    }
    grouped.get(group)!.push(server);
  }

  return (
    <ScrollArea className="h-full">
      <div className="space-y-6">
        {Array.from(grouped.entries()).map(([group, groupServers]) => (
          <div key={group}>
            <h3 className="mb-3 text-xs font-medium uppercase tracking-wider text-muted-foreground">
              {group}
            </h3>
            <div className="grid gap-3">
              {groupServers.map((server) => (
                <ServerCard
                  key={server.id}
                  server={server}
                  onStart={onStart}
                  onStop={onStop}
                  onEdit={onEdit}
                  onDelete={onDelete}
                  onTestConnectivity={onTestConnectivity}
                />
              ))}
            </div>
          </div>
        ))}
      </div>
    </ScrollArea>
  );
}
