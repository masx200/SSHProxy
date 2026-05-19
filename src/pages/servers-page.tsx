import { useState } from "react";
import { Button } from "@/components/ui/button";
import { ServerList } from "@/components/server/server-list";
import { ServerForm, type ServerFormData } from "@/components/server/server-form";
import { useServers, useCreateServer, useDeleteServer } from "@/hooks/use-servers";
import { useStartProxy, useStopProxy } from "@/hooks/use-proxy-status";
import { testConnectivity } from "@/lib/tauri";
import { Plus } from "lucide-react";
import type { ServerConfig } from "@/lib/constants";

export default function ServersPage() {
  const { data: servers = [], isLoading } = useServers();
  const createServerMutation = useCreateServer();
  const deleteServerMutation = useDeleteServer();
  const startProxyMutation = useStartProxy();
  const stopProxyMutation = useStopProxy();

  const [showForm, setShowForm] = useState(false);
  const [editingServer, setEditingServer] = useState<ServerConfig | null>(null);
  const [_testingId, setTestingId] = useState<number | null>(null);

  const handleCreate = async (data: ServerFormData) => {
    await createServerMutation.mutateAsync(data as any);
    setShowForm(false);
  };

  const handleStart = (id: number) => {
    startProxyMutation.mutate(id);
  };

  const handleStop = (id: number) => {
    stopProxyMutation.mutate(id);
  };

  const handleEdit = (id: number) => {
    const server = servers.find((s) => s.id === id);
    if (server) {
      setEditingServer(server);
    }
  };

  const handleDelete = async (id: number) => {
    await deleteServerMutation.mutateAsync(id);
  };

  const handleTestConnectivity = async (id: number) => {
    setTestingId(id);
    try {
      const result = await testConnectivity(id);
      // Show result as alert for simplicity
      const steps = [
        result.dns_ok ? "✓ DNS" : "✗ DNS",
        result.tcp_ok ? "✓ TCP" : "✗ TCP",
        result.ssh_ok ? "✓ SSH" : "✗ SSH",
        result.command_ok ? "✓ 命令" : "✗ 命令",
      ];
      alert(`连通性测试:\n${steps.join("\n")}${result.error_message ? "\n错误: " + result.error_message : ""}`);
    } catch (e) {
      alert(`测试失败: ${e}`);
    } finally {
      setTestingId(null);
    }
  };

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-center justify-between pb-4">
        <div>
          <h2 className="text-lg font-semibold">服务器管理</h2>
          <p className="text-sm text-muted-foreground">
            管理 SSH 代理服务器配置
          </p>
        </div>
        <Button onClick={() => setShowForm(true)} size="sm">
          <Plus className="mr-1 h-4 w-4" />
          添加服务器
        </Button>
      </div>

      {isLoading ? (
        <div className="flex flex-1 items-center justify-center text-muted-foreground">
          加载中...
        </div>
      ) : (
        <ServerList
          servers={servers}
          onStart={handleStart}
          onStop={handleStop}
          onEdit={handleEdit}
          onDelete={handleDelete}
          onTestConnectivity={handleTestConnectivity}
        />
      )}

      <ServerForm
        open={showForm}
        onOpenChange={setShowForm}
        onSubmit={handleCreate}
      />

      {editingServer && (
        <ServerForm
          open={!!editingServer}
          onOpenChange={(open) => {
            if (!open) setEditingServer(null);
          }}
          server={editingServer}
          onSubmit={async (_data) => {
            // Update logic would go here
            setEditingServer(null);
          }}
        />
      )}
    </div>
  );
}
