import { LogPanel } from "@/components/log/log-panel";
import { useLogs } from "@/hooks/use-logs";

export default function LogsPage() {
  const { logs, filter, setFilter, clearLogs } = useLogs();

  return (
    <div className="flex h-full flex-col">
      <div className="pb-4">
        <h2 className="text-lg font-semibold">日志</h2>
        <p className="text-sm text-muted-foreground">实时查看应用日志</p>
      </div>
      <div className="flex-1 overflow-hidden rounded-lg border border-border">
        <LogPanel
          logs={logs}
          levelFilter={filter.minLevel || "Info"}
          keywordFilter={filter.keyword || ""}
          onLevelFilterChange={(level) => setFilter({ ...filter, minLevel: level })}
          onKeywordFilterChange={(keyword) => setFilter({ ...filter, keyword })}
          onClear={clearLogs}
        />
      </div>
    </div>
  );
}
