import { useSyncExternalStore } from "react";
import { onThemeChange } from "@/lib/appearance";

/** "dark" | "light" as currently shown (follows the system when set to system). */
export function useResolvedTheme(): "dark" | "light" {
  return useSyncExternalStore(onThemeChange, () => (document.documentElement.dataset.theme === "light" ? "light" : "dark"));
}
