import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import type {
  ExportEstimate, ExportPreset, ExportSettings, Job, Op, ProjectBundle, ProjectSummary, Settings, Snapshot, Suggestion, ToolStatus,
} from "./types";

export const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const fileSrc = (path: string | null | undefined) => (path ? convertFileSrc(path) : "");

export const api = {
  checkTools: () => invoke<ToolStatus>("check_tools"),
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (settings: Settings) => invoke<Settings>("update_settings", { settings }),
  appPaths: () => invoke<{ dataDir: string; cacheDir: string }>("app_paths"),
  clearCache: () => invoke<number>("clear_cache"),

  listProjects: () => invoke<ProjectSummary[]>("list_projects"),
  createProject: (name: string) => invoke<ProjectSummary>("create_project", { name }),
  renameProject: (projectId: string, name: string) => invoke<void>("rename_project", { projectId, name }),
  deleteProject: (projectId: string) => invoke<void>("delete_project", { projectId }),
  openProject: (projectId: string) => invoke<ProjectBundle>("open_project", { projectId }),
  getBundle: (projectId: string) => invoke<ProjectBundle>("get_bundle", { projectId }),
  importMedia: (projectId: string, paths: string[]) => invoke<{ bundle: ProjectBundle; errors: string[] }>("import_media", { projectId, paths }),
  confirmPartOrder: (projectId: string, assetIds: string[]) => invoke<ProjectBundle>("confirm_part_order", { projectId, assetIds }),

  applyEdit: (projectId: string, expectedSeq: number, op: Op) => invoke<Snapshot>("apply_edit", { projectId, expectedSeq, op }),
  undo: (projectId: string) => invoke<Snapshot>("undo_edit", { projectId }),
  redo: (projectId: string) => invoke<Snapshot>("redo_edit", { projectId }),

  resolveSuggestion: (projectId: string, suggestionId: string, approve: boolean, expectedSeq: number) =>
    invoke<{ snapshot: Snapshot; suggestions: Suggestion[] }>("resolve_suggestion", { projectId, suggestionId, approve, expectedSeq }),
  approveAllSafe: (projectId: string, expectedSeq: number) =>
    invoke<{ snapshot: Snapshot; suggestions: Suggestion[] }>("approve_all_safe", { projectId, expectedSeq }),
  startAnalysis: (projectId: string, assetIds: string[]) => invoke<string>("start_analysis", { projectId, assetIds }),
  getWaveform: (assetId: string) => invoke<string>("get_waveform", { assetId }),

  saveOverlayRaster: (projectId: string, overlayId: string, pngBase64: string) =>
    invoke<string>("save_overlay_raster", { projectId, overlayId, pngBase64 }),
  allowImage: (path: string) => invoke<void>("allow_image", { path }),

  listExportPresets: () => invoke<ExportPreset[]>("list_export_presets"),
  saveExportPreset: (name: string, config: Partial<ExportSettings>) => invoke<ExportPreset[]>("save_export_preset", { name, config }),
  deleteExportPreset: (id: string) => invoke<ExportPreset[]>("delete_export_preset", { id }),
  estimateExport: (projectId: string, settings: ExportSettings) => invoke<ExportEstimate>("estimate_export", { projectId, settings }),
  startExport: (projectId: string, settings: ExportSettings) => invoke<string>("start_export", { projectId, settings }),
  cancelJob: (jobId: string) => invoke<boolean>("cancel_job", { jobId }),
  listJobs: () => invoke<Job[]>("list_jobs"),
};
