import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import type {
  AiStatus, BulkApproval, ClipInfo, ContentPack, MusicInfo, Cue, CueStyle, EngineStatus, Transcript,
  ChapterView, ExportEstimate, ExportPreset, ExportSettings, Job, Op, ProjectBundle, ProjectSummary, Protection, Settings, Snapshot, Suggestion, ToolStatus,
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
  approveSuggestions: (projectId: string, suggestionIds: string[], expectedSeq: number) =>
    invoke<BulkApproval>("approve_suggestions", { projectId, suggestionIds, expectedSeq }),
  startAutoEdit: (projectId: string, options: { aiFumbles: boolean }) => invoke<string>("start_auto_edit", { projectId, options }),
  startAnalysis: (projectId: string, assetIds: string[]) => invoke<string>("start_analysis", { projectId, assetIds }),
  getWaveform: (assetId: string) => invoke<string>("get_waveform", { assetId }),

  saveOverlayRaster: (projectId: string, overlayId: string, pngBase64: string) =>
    invoke<string>("save_overlay_raster", { projectId, overlayId, pngBase64 }),
  allowImage: (path: string) => invoke<void>("allow_image", { path }),
  probeMusic: (path: string) => invoke<MusicInfo>("probe_music", { path }),
  allowMusic: (path: string) => invoke<void>("allow_music", { path }),
  probeClip: (path: string) => invoke<ClipInfo>("probe_clip", { path }),
  allowClip: (path: string) => invoke<void>("allow_clip", { path }),

  protectRange: (projectId: string, startUs: number, endUs: number, reason: string) =>
    invoke<Protection[]>("protect_range", { projectId, startUs, endUs, reason }),
  removeProtection: (projectId: string, id: string) => invoke<Protection[]>("remove_protection", { projectId, id }),
  getChapters: (projectId: string) => invoke<ChapterView>("get_chapters", { projectId }),

  listExportPresets: () => invoke<ExportPreset[]>("list_export_presets"),
  saveExportPreset: (name: string, config: Partial<ExportSettings>) => invoke<ExportPreset[]>("save_export_preset", { name, config }),
  deleteExportPreset: (id: string) => invoke<ExportPreset[]>("delete_export_preset", { id }),
  estimateExport: (projectId: string, settings: ExportSettings) => invoke<ExportEstimate>("estimate_export", { projectId, settings }),
  startExport: (projectId: string, settings: ExportSettings) => invoke<string>("start_export", { projectId, settings }),
  cancelJob: (jobId: string) => invoke<boolean>("cancel_job", { jobId }),
  listJobs: () => invoke<Job[]>("list_jobs"),

  // Transcription, speech edits, captions
  transcriptionStatus: () => invoke<EngineStatus>("transcription_status"),
  startTranscription: (projectId: string, assetIds: string[], force: boolean) => invoke<string>("start_transcription", { projectId, assetIds, force }),
  getTranscripts: (projectId: string) => invoke<Transcript[]>("get_transcripts", { projectId }),
  correctWord: (projectId: string, assetId: string, wordId: string, text: string) => invoke<Transcript>("correct_word", { projectId, assetId, wordId, text }),
  cutWords: (projectId: string, assetId: string, wordIds: string[], expectedSeq: number) => invoke<Snapshot>("cut_words", { projectId, assetId, wordIds, expectedSeq }),
  detectSpeechEdits: (projectId: string) => invoke<{ snapshot: Snapshot; suggestions: Suggestion[] }>("detect_speech_edits", { projectId }),
  getCaptionCues: (projectId: string, style: CueStyle) => invoke<Cue[]>("get_caption_cues", { projectId, style }),
  exportCaptions: (projectId: string, destPath: string, format: "srt" | "vtt", style: CueStyle, overwrite: boolean) =>
    invoke<string>("export_captions", { projectId, destPath, format, style, overwrite }),

  // AI (keys go to the OS keychain; never returned)
  aiStatus: () => invoke<AiStatus>("ai_status"),
  setAiKey: (provider: string, key: string) => invoke<AiStatus>("set_ai_key", { provider, key }),
  deleteAiKey: (provider: string) => invoke<AiStatus>("delete_ai_key", { provider }),
  testAi: () => invoke<string>("test_ai"),
  listOllamaModels: () => invoke<string[]>("list_ollama_models"),
  startAiTask: (projectId: string, task: "content" | "fumbles") => invoke<string>("start_ai_task", { projectId, task }),
  getAiContent: (projectId: string) => invoke<ContentPack | null>("get_ai_content", { projectId }),
  saveAiContent: (projectId: string, content: ContentPack) => invoke<ContentPack>("save_ai_content", { projectId, content }),
  applyAiChapterTitles: (projectId: string, expectedSeq: number) => invoke<Snapshot>("apply_ai_chapter_titles", { projectId, expectedSeq }),
};
