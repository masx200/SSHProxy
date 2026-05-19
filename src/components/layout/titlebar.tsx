import { Minus, Square, X } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";

export function Titlebar() {
  const appWindow = getCurrentWindow();

  const handleMinimize = async () => {
    await appWindow.minimize();
  };

  const handleMaximize = async () => {
    await appWindow.toggleMaximize();
  };

  const handleClose = async () => {
    await appWindow.close();
  };

  return (
    <div className="titlebar-drag flex h-9 items-center justify-between border-b border-border bg-card px-4">
      <div className="flex items-center gap-2">
        <span className="text-xs font-medium text-muted-foreground">
          SSHProxy v3
        </span>
      </div>
      <div className="titlebar-no-drag flex items-center gap-1">
        <button
          onClick={handleMinimize}
          className="flex h-6 w-6 items-center justify-center rounded-sm text-muted-foreground transition-colors-fast hover:bg-accent hover:text-accent-foreground"
        >
          <Minus className="h-3.5 w-3.5" />
        </button>
        <button
          onClick={handleMaximize}
          className="flex h-6 w-6 items-center justify-center rounded-sm text-muted-foreground transition-colors-fast hover:bg-accent hover:text-accent-foreground"
        >
          <Square className="h-3 w-3" />
        </button>
        <button
          onClick={handleClose}
          className="flex h-6 w-6 items-center justify-center rounded-sm text-muted-foreground transition-colors-fast hover:bg-destructive hover:text-destructive-foreground"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
}
