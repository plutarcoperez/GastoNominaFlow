import { create } from "zustand";

import type { SatMode } from "@/types";

export type Theme = "light" | "dark";

/**
 * Modo de generación del movimiento de Gasto Nómina:
 * `mock` (simulación, no escribe en Intelisis) o `real` (inserta en el ERP).
 * La generación se implementará en la siguiente etapa.
 */
export type GeneracionMode = "mock" | "real";

const THEME_KEY = "gastomina-theme";
export const SAT_MODE_KEY = "gastomina-sat-mode";
const DEFAULT_FOLDER_KEY = "gastomina-default-folder";
const GENERACION_MODE_KEY = "gastomina-generacion-mode";

function readTheme(): Theme {
  if (typeof document === "undefined") return "dark";
  if (document.documentElement.classList.contains("dark")) return "dark";
  const stored = localStorage.getItem(THEME_KEY);
  if (stored === "light" || stored === "dark") return stored;
  return window.matchMedia("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}

function readSatMode(): SatMode {
  const stored = localStorage.getItem(SAT_MODE_KEY);
  return stored === "real" ? "real" : "mock";
}

/**
 * Modo de generación. Por omisión **simulación**: la generación real escribe
 * en Intelisis, así que debe activarse a propósito.
 */
function readGeneracionMode(): GeneracionMode {
  const stored = localStorage.getItem(GENERACION_MODE_KEY);
  return stored === "real" ? "real" : "mock";
}

function readDefaultFolder(): string | null {
  return localStorage.getItem(DEFAULT_FOLDER_KEY);
}

interface SettingsState {
  theme: Theme;
  satMode: SatMode;
  generacionMode: GeneracionMode;
  defaultFolder: string | null;
  setTheme: (theme: Theme) => void;
  toggleTheme: () => void;
  setSatMode: (mode: SatMode) => void;
  setGeneracionMode: (mode: GeneracionMode) => void;
  setDefaultFolder: (folder: string | null) => void;
}

export const useSettingsStore = create<SettingsState>((set, get) => ({
  theme: readTheme(),
  satMode: readSatMode(),
  generacionMode: readGeneracionMode(),
  defaultFolder: readDefaultFolder(),

  setTheme: (theme) => {
    localStorage.setItem(THEME_KEY, theme);
    set({ theme });
  },

  toggleTheme: () => {
    const next: Theme = get().theme === "dark" ? "light" : "dark";
    localStorage.setItem(THEME_KEY, next);
    set({ theme: next });
  },

  setSatMode: (mode) => {
    localStorage.setItem(SAT_MODE_KEY, mode);
    set({ satMode: mode });
  },

  setGeneracionMode: (mode) => {
    localStorage.setItem(GENERACION_MODE_KEY, mode);
    set({ generacionMode: mode });
  },

  setDefaultFolder: (folder) => {
    if (folder) {
      localStorage.setItem(DEFAULT_FOLDER_KEY, folder);
    } else {
      localStorage.removeItem(DEFAULT_FOLDER_KEY);
    }
    set({ defaultFolder: folder });
  },
}));
