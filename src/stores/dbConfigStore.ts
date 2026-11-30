import { create } from "zustand";

import {
  getDbConfig,
  isTauri,
  reloadDbConfig,
  saveDbConfig,
} from "@/lib/tauri";
import type { DbConfig, DbMapping } from "@/types";

interface DbConfigState {
  config: DbConfig | null;
  loading: boolean;
  saving: boolean;
  error: string | null;
  load: () => Promise<void>;
  save: (entries: DbMapping[]) => Promise<void>;
  reload: () => Promise<void>;
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export const useDbConfigStore = create<DbConfigState>((set) => ({
  config: null,
  loading: false,
  saving: false,
  error: null,

  load: async () => {
    if (!isTauri) return;
    set({ loading: true, error: null });
    try {
      const config = await getDbConfig();
      set({ config, loading: false });
    } catch (error) {
      set({ loading: false, error: messageOf(error) });
    }
  },

  save: async (entries) => {
    if (!isTauri) return;
    set({ saving: true, error: null });
    try {
      const config = await saveDbConfig(entries);
      set({ config, saving: false });
    } catch (error) {
      set({ saving: false, error: messageOf(error) });
      throw error;
    }
  },

  reload: async () => {
    if (!isTauri) return;
    set({ loading: true, error: null });
    try {
      const config = await reloadDbConfig();
      set({ config, loading: false });
    } catch (error) {
      set({ loading: false, error: messageOf(error) });
    }
  },
}));
