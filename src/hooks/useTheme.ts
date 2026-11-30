import { useEffect } from "react";

import { useSettingsStore } from "@/stores/settingsStore";

/** Aplica el tema al documento y expone helpers para alternarlo. */
export function useTheme() {
  const theme = useSettingsStore((s) => s.theme);
  const toggleTheme = useSettingsStore((s) => s.toggleTheme);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark");
  }, [theme]);

  return { theme, toggleTheme };
}
