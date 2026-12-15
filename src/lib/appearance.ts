/**
 * Theme (dark / light / system) and UI zoom. The values live in Settings →
 * Appearance; a copy in localStorage applies them before settings load, so the
 * window does not flash the wrong theme or size at start.
 */
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { isTauri } from "@/ipc/api";

export type ThemePref = "dark" | "light" | "system";
export const UI_ZOOM_MIN = 0.7;
export const UI_ZOOM_MAX = 1.5;
export const UI_ZOOM_STEP = 0.1;

const KEY_THEME = "lcwd.theme";
const KEY_ZOOM = "lcwd.uiZoom";

const media = typeof window !== "undefined" ? window.matchMedia?.("(prefers-color-scheme: light)") : undefined;

export function asTheme(v: string | null | undefined): ThemePref {
  return v === "light" || v === "system" ? v : "dark";
}

export function resolvedTheme(pref: ThemePref): "dark" | "light" {
  if (pref === "system") return media?.matches ? "light" : "dark";
  return pref;
}

let current: ThemePref = "dark";
const listeners = new Set<() => void>();
export function onThemeChange(f: () => void) {
  listeners.add(f);
  return () => { listeners.delete(f); };
}

export function applyTheme(pref: ThemePref, animate = false) {
  current = pref;
  const root = document.documentElement;
  if (animate) {
    root.classList.add("theme-switching");
    window.setTimeout(() => root.classList.remove("theme-switching"), 250);
  }
  root.dataset.theme = resolvedTheme(pref);
  localStorage.setItem(KEY_THEME, pref);
  listeners.forEach((f) => f());
}

media?.addEventListener?.("change", () => { if (current === "system") applyTheme("system"); });

export const clampZoom = (z: number) => Math.round(Math.min(UI_ZOOM_MAX, Math.max(UI_ZOOM_MIN, z)) * 100) / 100;

/** Scales the whole interface (like browser zoom). Native webview zoom in the app. */
export async function applyZoom(z: number) {
  const zoom = clampZoom(z);
  localStorage.setItem(KEY_ZOOM, String(zoom));
  // The macOS window buttons do not scale with the page: keep their space constant.
  document.documentElement.style.setProperty("--app-zoom", String(zoom));
  if (isTauri() && !new URLSearchParams(location.search).has("preview")) {
    await getCurrentWebview().setZoom(zoom);
  } else {
    document.documentElement.style.setProperty("--ui-zoom", String(zoom));
  }
  return zoom;
}

/** Applies the last-used appearance immediately at start-up. */
export function applyStoredAppearance() {
  applyTheme(asTheme(localStorage.getItem(KEY_THEME)));
  const z = parseFloat(localStorage.getItem(KEY_ZOOM) ?? "1");
  if (Number.isFinite(z) && z !== 1) void applyZoom(z).catch(() => {});
}
