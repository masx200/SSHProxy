import { useState, useEffect, useCallback } from "react";
import { onLogNew } from "@/lib/tauri";
import type { LogEntry } from "@/lib/constants";

const MAX_LOG_ENTRIES = 10000;

/** Hook for managing log entries with real-time updates. */
export function useLogs() {
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [filter, setFilter] = useState<{
    minLevel?: string;
    keyword?: string;
    serverId?: number;
  }>({});

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    (async () => {
      unlisten = await onLogNew((entry) => {
        setLogs((prev) => {
          const newLogs = [...prev, entry];
          // Trim to max size
          if (newLogs.length > MAX_LOG_ENTRIES) {
            return newLogs.slice(newLogs.length - MAX_LOG_ENTRIES);
          }
          return newLogs;
        });
      });
    })();

    return () => {
      unlisten?.();
    };
  }, []);

  const filteredLogs = logs.filter((log) => {
    if (filter.minLevel) {
      const levels = ["Trace", "Debug", "Info", "Warn", "Error"];
      const minIdx = levels.indexOf(filter.minLevel);
      const logIdx = levels.indexOf(log.level);
      if (logIdx < minIdx) return false;
    }
    if (filter.keyword) {
      const kw = filter.keyword.toLowerCase();
      if (
        !log.message.toLowerCase().includes(kw) &&
        !log.target.toLowerCase().includes(kw)
      ) {
        return false;
      }
    }
    if (filter.serverId !== undefined && log.server_id !== filter.serverId) {
      return false;
    }
    return true;
  });

  const clearLogs = useCallback(() => setLogs([]), []);

  return { logs: filteredLogs, filter, setFilter, clearLogs };
}
