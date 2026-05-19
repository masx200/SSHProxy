import { Badge } from "@/components/ui/badge";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Input } from "@/components/ui/input";
import { Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { LogEntry, LogLevel } from "@/lib/constants";

interface LogPanelProps {
  logs: LogEntry[];
  levelFilter: string;
  keywordFilter: string;
  onLevelFilterChange: (level: string) => void;
  onKeywordFilterChange: (keyword: string) => void;
  onClear: () => void;
}

const levelColors: Record<LogLevel, string> = {
  Trace: "bg-zinc-500",
  Debug: "bg-blue-500",
  Info: "bg-green-500",
  Warn: "bg-yellow-500",
  Error: "bg-red-500",
};

export function LogPanel({
  logs,
  levelFilter,
  keywordFilter,
  onLevelFilterChange,
  onKeywordFilterChange,
  onClear,
}: LogPanelProps) {
  return (
    <div className="flex h-full flex-col">
      <div className="flex items-center gap-2 border-b border-border px-3 py-2">
        <Select value={levelFilter} onValueChange={onLevelFilterChange}>
          <SelectTrigger className="h-7 w-28 text-xs">
            <SelectValue placeholder="日志级别" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="Trace">Trace</SelectItem>
            <SelectItem value="Debug">Debug</SelectItem>
            <SelectItem value="Info">Info</SelectItem>
            <SelectItem value="Warn">Warn</SelectItem>
            <SelectItem value="Error">Error</SelectItem>
          </SelectContent>
        </Select>
        <Input
          className="h-7 flex-1 text-xs"
          placeholder="搜索日志..."
          value={keywordFilter}
          onChange={(e) => onKeywordFilterChange(e.target.value)}
        />
        <Button variant="ghost" size="icon" className="h-7 w-7" onClick={onClear}>
          <Trash2 className="h-3.5 w-3.5" />
        </Button>
      </div>
      <ScrollArea className="flex-1">
        <div className="space-y-0.5 p-2 font-mono text-xs">
          {logs.map((log, i) => (
            <div
              key={i}
              className="flex items-start gap-2 rounded px-2 py-1 hover:bg-accent/50"
            >
              <span className="text-muted-foreground">{log.timestamp}</span>
              <Badge
                variant="outline"
                className={`h-4 px-1 text-[9px] ${levelColors[log.level]} text-white border-0`}
              >
                {log.level}
              </Badge>
              <span className="flex-1 break-all">{log.message}</span>
              {log.target && (
                <span className="text-muted-foreground">{log.target}</span>
              )}
            </div>
          ))}
          {logs.length === 0 && (
            <div className="py-8 text-center text-muted-foreground">
              暂无日志
            </div>
          )}
        </div>
      </ScrollArea>
    </div>
  );
}
