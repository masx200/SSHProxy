import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

import type { AppSettings, LogLevel } from "@/lib/constants";

interface SettingsPanelProps {
  settings: AppSettings;
  onSettingsChange: (settings: AppSettings) => void;
}

export function SettingsPanel({ settings, onSettingsChange }: SettingsPanelProps) {
  const updateSetting = <K extends keyof AppSettings>(
    key: K,
    value: AppSettings[K]
  ) => {
    onSettingsChange({ ...settings, [key]: value });
  };

  return (
    <div className="space-y-6">
      {/* Proxy Defaults */}
      <Card>
        <CardHeader>
          <CardTitle className="text-sm">代理默认配置</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="grid grid-cols-2 gap-4">
            <div className="space-y-2">
              <Label>默认 SOCKS5 端口</Label>
              <Input
                type="number"
                value={settings.default_socks5_port}
                onChange={(e) =>
                  updateSetting("default_socks5_port", Number(e.target.value))
                }
                min={1024}
                max={65535}
              />
            </div>
            <div className="space-y-2">
              <Label>默认 HTTP 端口</Label>
              <Input
                type="number"
                value={settings.default_http_port}
                onChange={(e) =>
                  updateSetting("default_http_port", Number(e.target.value))
                }
                min={1024}
                max={65535}
              />
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Auto Reconnect */}
      <Card>
        <CardHeader>
          <CardTitle className="text-sm">自动重连</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex items-center justify-between">
            <Label>启用自动重连</Label>
            <Switch
              checked={settings.auto_reconnect_enabled}
              onCheckedChange={(v) =>
                updateSetting("auto_reconnect_enabled", v)
              }
            />
          </div>
          <div className="flex items-center justify-between">
            <Label>活跃流量豁免</Label>
            <Switch
              checked={settings.active_traffic_exempt}
              onCheckedChange={(v) =>
                updateSetting("active_traffic_exempt", v)
              }
            />
          </div>
          <div className="grid grid-cols-3 gap-4">
            <div className="space-y-2">
              <Label>检查间隔 (秒)</Label>
              <Input
                type="number"
                value={settings.health_check_interval_secs}
                onChange={(e) =>
                  updateSetting(
                    "health_check_interval_secs",
                    Number(e.target.value)
                  )
                }
                min={5}
                max={300}
              />
            </div>
            <div className="space-y-2">
              <Label>连续失败阈值</Label>
              <Input
                type="number"
                value={settings.consecutive_failure_threshold}
                onChange={(e) =>
                  updateSetting(
                    "consecutive_failure_threshold",
                    Number(e.target.value)
                  )
                }
                min={1}
                max={10}
              />
            </div>
            <div className="space-y-2">
              <Label>最大退避时间 (秒)</Label>
              <Input
                type="number"
                value={settings.reconnect_max_backoff_secs}
                onChange={(e) =>
                  updateSetting(
                    "reconnect_max_backoff_secs",
                    Number(e.target.value)
                  )
                }
                min={10}
                max={600}
              />
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Failover */}
      <Card>
        <CardHeader>
          <CardTitle className="text-sm">故障切换</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex items-center justify-between">
            <Label>启用故障切换</Label>
            <Switch
              checked={settings.failover_enabled}
              onCheckedChange={(v) =>
                updateSetting("failover_enabled", v)
              }
            />
          </div>
          <div className="space-y-2">
            <Label>故障切换阈值</Label>
            <Input
              type="number"
              value={settings.failover_threshold}
              onChange={(e) =>
                updateSetting("failover_threshold", Number(e.target.value))
              }
              min={1}
              max={10}
            />
          </div>
        </CardContent>
      </Card>

      {/* General */}
      <Card>
        <CardHeader>
          <CardTitle className="text-sm">通用</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="space-y-2">
            <Label>日志级别</Label>
            <Select
              value={settings.log_level}
              onValueChange={(v) => updateSetting("log_level", v as LogLevel)}
            >
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="Trace">Trace</SelectItem>
                <SelectItem value="Debug">Debug</SelectItem>
                <SelectItem value="Info">Info</SelectItem>
                <SelectItem value="Warn">Warn</SelectItem>
                <SelectItem value="Error">Error</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div className="flex items-center justify-between">
            <Label>开机自启</Label>
            <Switch
              checked={settings.auto_start}
              onCheckedChange={(v) => updateSetting("auto_start", v)}
            />
          </div>
          <div className="flex items-center justify-between">
            <Label>最小化到托盘</Label>
            <Switch
              checked={settings.minimize_to_tray}
              onCheckedChange={(v) => updateSetting("minimize_to_tray", v)}
            />
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
