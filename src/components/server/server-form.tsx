import { useState } from "react";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogFooter,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import type { ServerConfig, AuthType } from "@/lib/constants";

interface ServerFormProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  server?: ServerConfig | null;
  onSubmit: (data: ServerFormData) => void;
}

export interface ServerFormData {
  name: string;
  host: string;
  port: number;
  username: string;
  password: string | null;
  private_key: string | null;
  private_key_passphrase: string | null;
  auth_type: AuthType;
  socks5_port: number;
  http_port: number;
  group_name: string | null;
}

export function ServerForm({
  open,
  onOpenChange,
  server,
  onSubmit,
}: ServerFormProps) {
  const isEditing = !!server;

  const [name, setName] = useState(server?.name ?? "");
  const [host, setHost] = useState(server?.host ?? "");
  const [port, setPort] = useState(server?.port ?? 22);
  const [username, setUsername] = useState(server?.username ?? "");
  const [password, setPassword] = useState("");
  const [privateKey, setPrivateKey] = useState("");
  const [passphrase, setPassphrase] = useState("");
  const [authType, setAuthType] = useState<AuthType>(
    server?.auth_type ?? "Password"
  );
  const [socks5Port, setSocks5Port] = useState(server?.socks5_port ?? 10800);
  const [httpPort, setHttpPort] = useState(server?.http_port ?? 8080);
  const [groupName, setGroupName] = useState(server?.group_name ?? "");

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    onSubmit({
      name,
      host,
      port,
      username,
      password: authType === "Password" ? password || null : null,
      private_key: authType === "PrivateKey" ? privateKey || null : null,
      private_key_passphrase:
        authType === "PrivateKey" && passphrase ? passphrase : null,
      auth_type: authType,
      socks5_port: socks5Port,
      http_port: httpPort,
      group_name: groupName || null,
    });
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-[480px]">
        <DialogHeader>
          <DialogTitle>{isEditing ? "编辑服务器" : "添加服务器"}</DialogTitle>
        </DialogHeader>
        <form onSubmit={handleSubmit} className="space-y-4">
          <div className="grid grid-cols-2 gap-4">
            <div className="col-span-2 space-y-2">
              <Label htmlFor="name">名称</Label>
              <Input
                id="name"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="服务器名称"
                required
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="host">主机</Label>
              <Input
                id="host"
                value={host}
                onChange={(e) => setHost(e.target.value)}
                placeholder="192.168.1.1"
                required
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="port">端口</Label>
              <Input
                id="port"
                type="number"
                value={port}
                onChange={(e) => setPort(Number(e.target.value))}
                min={1}
                max={65535}
                required
              />
            </div>
            <div className="col-span-2 space-y-2">
              <Label htmlFor="username">用户名</Label>
              <Input
                id="username"
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                placeholder="root"
                required
              />
            </div>
            <div className="col-span-2 space-y-2">
              <Label>认证方式</Label>
              <Select
                value={authType}
                onValueChange={(v) => setAuthType(v as AuthType)}
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="Password">密码</SelectItem>
                  <SelectItem value="PrivateKey">私钥</SelectItem>
                </SelectContent>
              </Select>
            </div>
            {authType === "Password" ? (
              <div className="col-span-2 space-y-2">
                <Label htmlFor="password">
                  密码{isEditing ? " (留空保持不变)" : ""}
                </Label>
                <Input
                  id="password"
                  type="password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder={isEditing ? "••••••••" : "输入密码"}
                />
              </div>
            ) : (
              <>
                <div className="col-span-2 space-y-2">
                  <Label htmlFor="private-key">
                    私钥{isEditing ? " (留空保持不变)" : ""}
                  </Label>
                  <textarea
                    id="private-key"
                    className="flex min-h-[80px] w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm shadow-sm placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
                    value={privateKey}
                    onChange={(e) => setPrivateKey(e.target.value)}
                    placeholder="-----BEGIN OPENSSH PRIVATE KEY-----&#10;...&#10;-----END OPENSSH PRIVATE KEY-----"
                  />
                </div>
                <div className="col-span-2 space-y-2">
                  <Label htmlFor="passphrase">私钥密码 (可选)</Label>
                  <Input
                    id="passphrase"
                    type="password"
                    value={passphrase}
                    onChange={(e) => setPassphrase(e.target.value)}
                    placeholder="私钥密码"
                  />
                </div>
              </>
            )}
            <div className="space-y-2">
              <Label htmlFor="socks5-port">SOCKS5 端口</Label>
              <Input
                id="socks5-port"
                type="number"
                value={socks5Port}
                onChange={(e) => setSocks5Port(Number(e.target.value))}
                min={1024}
                max={65535}
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="http-port">HTTP 端口</Label>
              <Input
                id="http-port"
                type="number"
                value={httpPort}
                onChange={(e) => setHttpPort(Number(e.target.value))}
                min={1024}
                max={65535}
              />
            </div>
            <div className="col-span-2 space-y-2">
              <Label htmlFor="group">分组 (可选)</Label>
              <Input
                id="group"
                value={groupName}
                onChange={(e) => setGroupName(e.target.value)}
                placeholder="分组名称"
              />
            </div>
          </div>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => onOpenChange(false)}
            >
              取消
            </Button>
            <Button type="submit">{isEditing ? "保存" : "添加"}</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
