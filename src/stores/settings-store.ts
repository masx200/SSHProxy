import { create } from "zustand";
import type { AppSettings } from "@/lib/constants";

interface SettingsStore {
  settings: AppSettings | null;
  loading: boolean;
  setSettings: (settings: AppSettings) => void;
  setLoading: (loading: boolean) => void;
}

export const useSettingsStore = create<SettingsStore>((set) => ({
  settings: null,
  loading: false,
  setSettings: (settings) => set({ settings }),
  setLoading: (loading) => set({ loading }),
}));
