import { create } from "zustand";
import { api } from "@/ipc/api";
import type { Job, Settings, ToolStatus } from "@/ipc/types";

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
  loadSettings: async () => set({ settings: await api.getSettings() }),
  saveSettings: async (s) => {
    const saved = await api.updateSettings(s);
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
}));
