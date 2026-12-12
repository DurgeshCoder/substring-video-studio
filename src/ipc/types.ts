// Mirrors the Rust serde types (camelCase). Keep in sync with src-tauri/src.

export type JoinKind = "crossfade" | "dip" | "zoom" | "blur" | "cut";
export type AnimKind = "none" | "fade" | "slideUp" | "slideLeft" | "zoom" | "blur";
export type OverlayKind = "text" | "image";

export interface Part { id: string; assetId: string; sourceInUs: number; sourceOutUs: number; assetDurationUs: number; speed: number }
export interface Join { kind: JoinKind; durationUs: number }
export interface Anim { kind: AnimKind; durationUs: number }

export interface TextStyle {
  fontFamily: string;
  fontWeight: number;
  fontSize: number; // px at 1080p reference
  color: string;
  align: "left" | "center" | "right";
  bgColor: string;
  bgOpacity: number;
  bgRadius: number;
  padding: number;
  shadow: boolean;
  outlineColor: string;
  outlineWidth: number;
  italic: boolean;
  lineHeight: number;
}
export interface ImageStyle { radius: number; borderColor: string; borderWidth: number; fit: "contain" | "cover" }

export interface Overlay {
  id: string;
  kind: OverlayKind;
  name: string;
  track: number;
  startUs: number;
  endUs: number;
  x: number; y: number; w: number; h: number;
  opacity: number;
  animIn: Anim;
  animOut: Anim;
  style: Partial<TextStyle & ImageStyle> & Record<string, unknown>;
  text: string | null;
  imagePath: string | null;
  rasterPath: string | null;
}

export interface Timeline { parts: Part[]; joins: Join[]; fadeInUs: number; fadeOutUs: number; overlays: Overlay[]; joinPauseUs: number }

export interface PartLayout { partId: string; assetId: string; sourceInUs: number; sourceOutUs: number; outStartUs: number; outEndUs: number; speed: number; audioLeadFadeUs: number; audioTailFadeUs: number }
export interface JoinLayout { kind: JoinKind; requestedUs: number; effectiveUs: number; clamped: boolean; outStartUs: number; tightenedUs: number; speechGapUs: number | null }
export interface FadeLayout { videoUs: number; audioUs: number }
export interface Layout { totalUs: number; parts: PartLayout[]; joins: JoinLayout[]; fadeIn: FadeLayout; fadeOut: FadeLayout }

export interface Snapshot { projectId: string; seq: number; label: string; timeline: Timeline; layout: Layout; canUndo: boolean; canRedo: boolean }

export interface AudioStream { audioIndex: number; streamIndex: number; codec: string; channels: number; sampleRate: number; title: string | null }
export interface MediaInfo {
  container: string; durationUs: number; videoCodec: string; width: number; height: number; fpsNum: number; fpsDen: number;
  variableFrameRate: boolean; pixFmt: string | null; keyframeIntervalUs: number | null; audio: AudioStream[];
  chapters: { startUs: number; endUs: number; title: string | null }[]; sizeBytes: number; previewNative: boolean;
}
export interface LevelStats { noiseFloorDb: number; speechDb: number; thresholdDb: number; reliable: boolean }
export interface EdgeAnalysis { analysisVersion: string; levels: LevelStats | null; speechStartUs: number | null; speechEndUs: number | null; notes: string[] }
export interface Filmstrip { path: string; intervalUs: number; count: number; cols: number; tileW: number; tileH: number }

export interface Asset {
  id: string; projectId: string; path: string; displayName: string; sizeBytes: number; durationUs: number; info: MediaInfo;
  partOrder: number; orderSource: string; analysis: EdgeAnalysis | null; analysisStatus: "pending" | "running" | "done" | "failed";
  filmstrip: Filmstrip | null; waveformPath: string | null; previewPath: string | null; missing: boolean;
}

export interface Suggestion {
  id: string; assetId: string; kind: "trim_start" | "trim_end" | "silent_gap"; startUs: number; endUs: number; reason: string;
  evidence: Record<string, unknown>; needsReview: boolean; status: "pending" | "approved" | "rejected" | "stale"; createdAt: string;
}

export interface ProjectSummary { id: string; name: string; createdAt: string; updatedAt: string; partCount: number; sourceDurationUs: number; orderConfirmed: boolean; thumbPath: string | null }
export interface OrderInfo { ambiguous: boolean; reasons: string[]; confirmed: boolean }
export interface ProjectBundle { project: ProjectSummary; assets: Asset[]; suggestions: Suggestion[]; snapshot: Snapshot; order: OrderInfo }

export interface Job { id: string; projectId: string | null; kind: "analysis" | "export"; status: "queued" | "running" | "validating" | "succeeded" | "failed" | "cancelled" | "interrupted"; stage: string | null; progress: number | null; error: string | null; outputPath: string | null; createdAt: string; updatedAt: string }

export interface ToolStatus { ffmpegPath: string | null; ffprobePath: string | null; ffmpegVersion: string | null; ffprobeVersion: string | null; hasLibx264: boolean; hasVideotoolbox: boolean; hasHevcVideotoolbox: boolean; ok: boolean; message: string }

/** "auto" exists only as a disabled choice: it needs measured qualification (AGENTS rule 3). */
export type GapAction = "cut" | "speed" | "auto";
export interface NormRect { x: number; y: number; w: number; h: number }
export interface Settings {
  general: { theme: string; uiScale: number; autosaveSecs: number };
  editing: { fadeInMs: number; fadeOutMs: number; joinKind: JoinKind; joinMs: number; joinPauseMs: number; snapping: boolean; defaultFont: string };
  trim: { leadInMs: number; tailMs: number; minSpeechMs: number; thresholdOffsetDb: number; teachingAudioIndex: number; webcamMasks: NormRect[] };
  gaps: { detect: boolean; minMs: number; padMs: number; action: GapAction; speed: number };
  export: { defaultDir: string | null; defaultPresetId: string | null; validateFullDecode: boolean };
  tools: { ffmpegPath: string | null; ffprobePath: string | null };
}

export interface ExportSettings {
  resolution: "original" | "1080p" | "720p" | "custom"; width: number | null; height: number | null;
  fps: "source" | "30" | "60"; codec: "h264" | "hevc"; quality: "high" | "balanced" | "small" | "custom"; bitrateKbps: number | null;
  encoder: "hardware" | "software"; audioBitrateKbps: number; range: "all" | "inout"; inUs: number | null; outUs: number | null;
  destPath: string; overwrite: boolean; writeReport: boolean;
}
export interface ExportPreset { id: string; name: string; config: Partial<ExportSettings>; builtin: boolean }
export interface ExportEstimate { durationUs: number; width: number; height: number; estimatedBytes: number; freeBytes: number | null; destExists: boolean; encoderNote: string | null }

export type Op =
  | { type: "setTrim"; partId: string; sourceInUs: number; sourceOutUs: number }
  | { type: "setJoin"; index: number; kind: JoinKind; durationUs: number }
  | { type: "setAllJoins"; kind: JoinKind; durationUs: number }
  | { type: "setFades"; fadeInUs: number; fadeOutUs: number }
  | { type: "setJoinPause"; pauseUs: number }
  | { type: "splitPart"; partId: string; atSourceUs: number; newPartId: string }
  | { type: "deletePart"; partId: string }
  | { type: "removeRange"; partId: string; startUs: number; endUs: number; newPartId: string }
  | { type: "speedRange"; partId: string; startUs: number; endUs: number; speed: number; midPartId: string; rightPartId: string }
  | { type: "reorderParts"; partIds: string[] }
  | { type: "addOverlay"; overlay: Overlay }
  | { type: "updateOverlay"; overlay: Overlay }
  | { type: "removeOverlay"; id: string }
  | { type: "batch"; ops: Op[]; label: string };

export interface AppError { code: string; message: string }
