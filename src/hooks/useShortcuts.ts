import { useEffect } from "react";
import { shortcutFor } from "@/lib/shortcuts";
import { runCommand, step, stepFrames } from "@/features/editor/commands";
import { useApp } from "@/stores/app";
import type { ShortcutId } from "@/lib/shortcuts";

const GLOBAL = new Set<ShortcutId>(["uiZoomIn", "uiZoomOut", "uiZoomReset", "toggleTheme"]);

function typing(e: KeyboardEvent) {
  const t = e.target as HTMLElement | null;
  return !!t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
}

/**
 * Global keyboard shortcuts (Camtasia for Mac defaults, see lib/shortcuts.ts).
 * K held + J/L steps one frame (⇧ for half a second), as in Camtasia.
 */
export function useShortcuts() {
  useEffect(() => {
    let kHeld = false;
    const onKey = (e: KeyboardEvent) => {
      // Interface zoom and theme work everywhere, also while typing or in a dialog.
      const global = shortcutFor(e);
      if (global && GLOBAL.has(global)) {
        e.preventDefault();
        runCommand(global);
        return;
      }
      if (typing(e) || e.isComposing) return;
      const dialogOpen = !!document.querySelector("[role=dialog]");
      const route = useApp.getState().route;
      // K + J / K + L chords.
      if (route === "editor" && !e.metaKey && !e.ctrlKey && !e.altKey && kHeld && (e.code === "KeyJ" || e.code === "KeyL") && !dialogOpen) {
        e.preventDefault();
        const dir = e.code === "KeyJ" ? -1 : 1;
        if (e.shiftKey) step(dir * 500_000);
        else stepFrames(dir);
        return;
      }
      if (e.code === "KeyK" && !e.metaKey && !e.ctrlKey && !e.altKey) kHeld = true;
      const id = shortcutFor(e);
      if (!id) return;
      // In dialogs only the sheet toggle and Escape-like keys pass through.
      if (dialogOpen && id !== "shortcuts") return;
      if (runCommand(id)) e.preventDefault();
    };
    const onUp = (e: KeyboardEvent) => {
      if (e.code === "KeyK") kHeld = false;
    };
    const onBlur = () => { kHeld = false; };
    // ⌘= / ⌘- / ⌘0 zoom the interface through our own command (saved in
    // Settings); the webview's built-in page zoom is kept out of the way.
    const onZoomKeys = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && !e.shiftKey && (e.code === "Equal" || e.code === "Minus" || e.code === "Digit0")) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("keydown", onZoomKeys);
    window.addEventListener("keyup", onUp);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keydown", onZoomKeys);
      window.removeEventListener("keyup", onUp);
      window.removeEventListener("blur", onBlur);
    };
  }, []);
}
