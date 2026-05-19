import React from "react";
import { Sidebar } from "./sidebar";
import { Titlebar } from "./titlebar";
import { StatusBar } from "./status-bar";
import { useProxyStateListener } from "@/hooks/use-proxy-status";
import { useTrafficListener } from "@/hooks/use-traffic";

interface AppLayoutProps {
  children: React.ReactNode;
}

export function AppLayout({ children }: AppLayoutProps) {
  // Initialize event listeners
  useProxyStateListener();
  useTrafficListener();

  return (
    <div className="flex h-screen w-screen flex-col bg-background text-foreground">
      <Titlebar />
      <div className="flex flex-1 overflow-hidden">
        <Sidebar />
        <main className="flex-1 overflow-auto p-6">{children}</main>
      </div>
      <StatusBar />
    </div>
  );
}
