import { Moon, Sun } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Tip } from "@/components/ui/tooltip";
import { useResolvedTheme } from "@/hooks/useResolvedTheme";
import { useApp } from "@/stores/app";

/** One-click dark/light switch (same as ⌘⇧L). */
export function ThemeToggle() {
  const resolved = useResolvedTheme();
  const setTheme = useApp((s) => s.setTheme);
  const dark = resolved === "dark";
  return (
    <Tip content={dark ? "Light theme" : "Dark theme"} k="toggleTheme">
      <Button variant="ghost" size="icon-sm" aria-label="Switch theme" onClick={() => setTheme(dark ? "light" : "dark")}>{dark ? <Sun /> : <Moon />}</Button>
    </Tip>
  );
}
