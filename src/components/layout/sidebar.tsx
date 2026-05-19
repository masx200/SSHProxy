import { Server, Settings, Activity, LogOut } from "lucide-react";
import { cn } from "@/lib/utils";
import { useState } from "react";

interface SidebarProps {
  className?: string;
}

const navItems = [
  { id: "servers", icon: Server, label: "服务器" },
  { id: "logs", icon: Activity, label: "日志" },
  { id: "settings", icon: Settings, label: "设置" },
];

export function Sidebar({ className }: SidebarProps) {
  const [activeId, setActiveId] = useState("servers");

  return (
    <aside
      className={cn(
        "flex w-56 flex-col border-r border-border bg-card",
        className
      )}
    >
      {/* Logo area */}
      <div className="flex items-center gap-2 px-4 py-3">
        <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-primary">
          <LogOut className="h-4 w-4 text-primary-foreground" />
        </div>
        <div>
          <h1 className="text-sm font-semibold text-foreground">SSHProxy</h1>
          <p className="text-[10px] text-muted-foreground">v3.0.0</p>
        </div>
      </div>

      {/* Navigation */}
      <nav className="flex-1 space-y-1 px-2 py-2">
        {navItems.map((item) => {
          const Icon = item.icon;
          const isActive = activeId === item.id;
          return (
            <button
              key={item.id}
              onClick={() => setActiveId(item.id)}
              className={cn(
                "flex w-full items-center gap-3 rounded-lg px-3 py-2 text-sm transition-colors-fast",
                isActive
                  ? "bg-primary/10 text-primary"
                  : "text-muted-foreground hover:bg-accent hover:text-accent-foreground"
              )}
            >
              <Icon className="h-4 w-4" />
              {item.label}
            </button>
          );
        })}
      </nav>
    </aside>
  );
}
