import { create } from "zustand";
import { api } from "@/ipc/api";
import type { Job, Settings, ToolStatus } from "@/ipc/types";
import { applyTheme, applyZoom, asTheme, clampZoom, type ThemePref } from "@/lib/appearance";
import { toast } from "sonner";

let zoomSaveTimer: ReturnType<typeof setTimeout> | null = null;

type Route = "home" | "editor" | "settings";

interface AppStore {
  route: Route;
  previousRoute: Route;
  projectId: string | null;
  settings: Settings | null;
  tools: ToolStatus | null;
  jobs: Record<string, Job>;
  jobsOpen: boolean;
  exportOpen: boolean;
  /** Home should open the New lecture dialog (⌘N). */
  newProjectRequested: boolean;
  requestNewProject: () => void;
  clearNewProject: () => void;
  go: (r: Route) => void;
  back: () => void;
  openProject: (id: string) => void;
  closeProject: () => void;
  loadSettings: () => Promise<void>;
  saveSettings: (s: Settings) => Promise<Settings>;
  refreshTools: () => Promise<void>;
  upsertJob: (j: Job) => void;
  loadJobs: () => Promise<void>;
  setJobsOpen: (o: boolean) => void;
  setExportOpen: (o: boolean) => void;
  /** Dark / light / system; applied at once and saved in Settings. */
  setTheme: (t: ThemePref) => void;
  /** Interface zoom (70–150 %); applied at once and saved in Settings. */
  setUiZoom: (z: number) => void;
}

export const useApp = create<AppStore>((set, get) => ({
  route: "home",
  previousRoute: "home",
  projectId: null,
  settings: null,
  tools: null,
  jobs: {},
  jobsOpen: false,
  exportOpen: false,
  newProjectRequested: false,
  requestNewProject: () => set({ newProjectRequested: true, route: "home" }),
  clearNewProject: () => set({ newProjectRequested: false }),
  go: (route) => set({ previousRoute: get().route, route }),
  back: () => set({ route: get().previousRoute === "settings" ? "home" : get().previousRoute }),
  openProject: (id) => set({ projectId: id, previousRoute: get().route, route: "editor" }),
  closeProject: () => set({ projectId: null, route: "home" }),
  loadSettings: async () => {
    const settings = await api.getSettings();
    syncAppearance(settings);
    set({ settings });
  },
  saveSettings: async (s) => {
    const saved = await api.updateSettings(s);
    syncAppearance(saved);
    set({ settings: saved });
    return saved;
  },
  refreshTools: async () => set({ tools: await api.checkTools() }),
  upsertJob: (j) => set({ jobs: { ...get().jobs, [j.id]: j } }),
  loadJobs: async () => {
    const list = await api.listJobs();
    set({ jobs: Object.fromEntries(list.map((j) => [j.id, j])) });
  },
  setJobsOpen: (jobsOpen) => set({ jobsOpen }),
  setExportOpen: (exportOpen) => set({ exportOpen }),
  setTheme: (t) => {
    applyTheme(t, true);
    const cur = get().settings;
    if (!cur) return;
    const next = { ...cur, general: { ...cur.general, theme: t } };
    set({ settings: next });
    void api.updateSettings(next).then((saved) => set({ settings: saved }), () => {});
  },
  setUiZoom: (z) => {
    const zoom = clampZoom(z);
    void applyZoom(zoom).catch(() => {});
    toast(`Zoom ${Math.round(zoom * 100)}%`, { id: "ui-zoom", duration: 1000 });
    const cur = get().settings;
    if (!cur) return;
    const next = { ...cur, general: { ...cur.general, uiScale: zoom } };
    set({ settings: next });
    if (zoomSaveTimer) clearTimeout(zoomSaveTimer);
    zoomSaveTimer = setTimeout(() => void api.updateSettings(get().settings ?? next).catch(() => {}), 600);
  },
}));

/** Keeps the window in step with saved appearance settings (theme, zoom). */
export function syncAppearance(s: Settings) {
  applyTheme(asTheme(s.general.theme));
  void applyZoom(s.general.uiScale || 1).catch(() => {});
}
