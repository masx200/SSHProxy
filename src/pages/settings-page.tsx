import { useEffect } from "react";
import { SettingsPanel } from "@/components/settings/settings-panel";
import { useSettingsStore } from "@/stores/settings-store";
import { getSettings, saveSettings } from "@/lib/tauri";
import type { AppSettings } from "@/lib/constants";

export default function SettingsPage() {
  const { settings, setSettings } = useSettingsStore();

  useEffect(() => {
    (async () => {
      try {
        const s = await getSettings();
        setSettings(s);
      } catch (e) {
        console.error("Failed to load settings:", e);
      }
    })();
  }, [setSettings]);

  const handleSettingsChange = async (newSettings: AppSettings) => {
    setSettings(newSettings);
    try {
      await saveSettings(newSettings);
    } catch (e) {
      console.error("Failed to save settings:", e);
    }
  };

  if (!settings) {
    return (
      <div className="flex h-full items-center justify-center text-muted-foreground">
        加载设置中...
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col">
      <div className="pb-4">
        <h2 className="text-lg font-semibold">设置</h2>
        <p className="text-sm text-muted-foreground">
          配置代理和应用程序行为
        </p>
      </div>
      <SettingsPanel
        settings={settings}
        onSettingsChange={handleSettingsChange}
      />
    </div>
  );
}
