// Mirrors the Rust serde types (camelCase). Keep in sync with src-tauri/src.

export type JoinKind = "crossfade" | "dip" | "zoom" | "blur" | "cut";
export type AnimKind = "none" | "fade" | "slideUp" | "slideLeft" | "slideDown" | "slideRight" | "zoom" | "pop" | "blur";
export type OverlayKind = "text" | "image" | "video";

export interface Part { id: string; assetId: string; sourceInUs: number; sourceOutUs: number; assetDurationUs: number; speed: number; volume: number }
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
  /** Optional second background colour: left → right gradient (modern templates). */
  bgColor2?: string;
  /** Optional accent bar on the left edge of the background, px at 1080p (0 = none). */
  accentWidth?: number;
  accentColor?: string;
  /** Optional thin border around the background, px at 1080p. */
  borderWidth?: number;
  borderColor?: string;
  uppercase?: boolean;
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
  /** Video clip source (kind "video" only). */
  clip?: VideoClipSource | null;
}
/** A video clip on a track (B-roll / picture-in-picture); the file is only read. */
export interface VideoClipSource { path: string; sourceInUs: number; mediaDurationUs: number; volume: number; hasAudio: boolean }
export interface ClipInfo { path: string; name: string; durationUs: number; width: number; height: number; hasAudio: boolean }

export interface Timeline { parts: Part[]; joins: Join[]; fadeInUs: number; fadeOutUs: number; overlays: Overlay[]; joinPauseUs: number; chapterTitles: Record<string, string>; chapterMarks: ChapterMark[]; tracks: OverlayTrack[]; music: MusicClip[] }
/** Track settings by index (backend timeline/model.rs). Tracks hold overlays, video clips and audio. */
export interface OverlayTrack { name: string; hidden: boolean; locked: boolean }
/** Audio clip (music, sound) on a track (backend timeline/model.rs MusicClip). */
export interface MusicClip {
  id: string; path: string; name: string;
  startUs: number; sourceInUs: number; durationUs: number; assetDurationUs: number;
  volume: number; fadeInUs: number; fadeOutUs: number;
  track: number;
}
export interface MusicInfo { path: string; name: string; durationUs: number }
export interface ChapterMark { id: string; assetId: string; sourceUs: number; title: string }

/** Chapters on the edited timeline (backend timeline/chapters.rs). */
export interface Chapter { key: string; startUs: number; endUs: number; title: string; origin: "part" | "recording" | "topic"; renamed: boolean }
export interface ChapterView { chapters: Chapter[]; youtubeOk: boolean; notes: string[]; youtubeText: string; totalUs: number }

export interface PartLayout { partId: string; assetId: string; sourceInUs: number; sourceOutUs: number; outStartUs: number; outEndUs: number; speed: number; volume: number; audioLeadFadeUs: number; audioTailFadeUs: number }
export interface JoinLayout { kind: JoinKind; requestedUs: number; effectiveUs: number; clamped: boolean; outStartUs: number; tightenedUs: number; speechGapUs: number | null; flashUs: number }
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

/** Edge/pause analysis kinds, transcript-based speech edits, and AI-proposed cuts. All speech/AI kinds are review-only. */
export type SuggestionKind = "trim_start" | "trim_end" | "silent_gap" | "filler" | "repeat" | "retake" | "ai_cut";
export const SPEECH_KINDS: SuggestionKind[] = ["filler", "repeat", "retake", "ai_cut"];
export interface Suggestion {
  id: string; assetId: string; kind: SuggestionKind; startUs: number; endUs: number; reason: string;
  evidence: Record<string, unknown>; needsReview: boolean; status: "pending" | "approved" | "rejected" | "stale"; createdAt: string;
}

export interface ProjectSummary { id: string; name: string; createdAt: string; updatedAt: string; partCount: number; sourceDurationUs: number; orderConfirmed: boolean; thumbPath: string | null }
export interface OrderInfo { ambiguous: boolean; reasons: string[]; confirmed: boolean }
/** Protected source range: suggestions touching it cannot be applied (backend policy.rs). */
export interface Protection { id: string; assetId: string; startUs: number; endUs: number; reason: string; origin: "user" | "analysis"; createdAt: string }
export interface ProjectBundle { project: ProjectSummary; assets: Asset[]; suggestions: Suggestion[]; snapshot: Snapshot; order: OrderInfo; protections: Protection[] }

export interface Job { id: string; projectId: string | null; kind: "analysis" | "export" | "transcription" | "ai" | "auto_edit"; status: "queued" | "running" | "validating" | "succeeded" | "failed" | "cancelled" | "interrupted"; stage: string | null; progress: number | null; error: string | null; outputPath: string | null; createdAt: string; updatedAt: string }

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
  transcription: { language: "auto" | "en" | "hi"; whisperPath: string | null; modelPath: string | null; vocabulary: string; threads: number; fillerWords: string[] };
  ai: { provider: AiProvider; model: string; baseUrl: string; allowCloud: boolean; maxCostUsd: number; timeoutSecs: number };
}

// ---------- transcription (backend transcribe/*) ----------
export interface Word { id: string; startUs: number; endUs: number; text: string; corrected?: string | null; p: number; unsupported: boolean }
export interface Segment { id: string; startUs: number; endUs: number; firstWord: number; endWord: number }
export interface Transcript {
  assetId: string; engine: string; model: string; language: string; configKey: string;
  /** "dtw": measured word times; "approximate": segment-level only. */
  wordTiming: "dtw" | "approximate"; words: Word[]; segments: Segment[]; notes: string[]; createdAt: string;
}
export interface EngineStatus { ok: boolean; whisperPath: string | null; modelPath: string | null; modelName: string | null; models: string[]; modelsDir: string; wordTiming: string; message: string }
export interface CueStyle { maxChars: number; maxUs: number; perWord: boolean }
export interface Cue { startUs: number; endUs: number; text: string }

// ---------- AI (backend ai/*, ai_service.rs) ----------
export type AiProvider = "none" | "anthropic" | "openai" | "gemini" | "ollama";
export interface AiStatus {
  provider: AiProvider; model: string; cloud: boolean; hasKey: boolean; consent: boolean; ready: boolean; message: string;
  priceKnown: boolean; priceInPerMtok: number; priceOutPerMtok: number; spentUsd: number; inputTokens: number; outputTokens: number;
}
export interface QuizItem { question: string; options: string[]; answerIndex: number; explanation: string }
/** A topic chapter proposed by the AI; times come from the transcript, not the AI. */
export interface TopicChapter { id: string; assetId: string; sourceUs: number; startUs: number; title: string }
export interface ContentPack {
  topics: TopicChapter[];
  titles: string[]; description: string; tags: string[]; summary: string; learningOutcomes: string[]; quiz: QuizItem[];
  chapters: { key: string; title: string }[]; provider: string; model: string; generatedAt: string;
}

export interface ExportSettings {
  resolution: "original" | "1080p" | "720p" | "custom"; width: number | null; height: number | null;
  fps: "source" | "30" | "60"; codec: "h264" | "hevc"; quality: "high" | "balanced" | "small" | "custom"; bitrateKbps: number | null;
  encoder: "hardware" | "software"; audioBitrateKbps: number; range: "all" | "inout"; inUs: number | null; outUs: number | null;
  destPath: string; overwrite: boolean; writeReport: boolean;
  /** EBU R128 two-pass normalization target (backend render/loudness.rs). */
  loudness: "off" | "youtube" | "course" | "podcast";
  /** Write the lecture chapters into the file (whole-lecture exports only). */
  embedChapters: boolean;
  /** Soft caption track from the transcript (viewers can switch it on). Whole-lecture exports only. */
  embedCaptions: boolean;
  /** Export-only voice clean-up before loudness: off | light (rumble + noise) | voice (+ gentle compressor). */
  audioCleanup: "off" | "light" | "voice";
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
  | { type: "setPartSpeed"; partId: string; speed: number }
  | { type: "setPartVolume"; partId: string; volume: number }
  | { type: "duplicatePart"; partId: string; newPartId: string }
  | { type: "setTracks"; tracks: OverlayTrack[] }
  | { type: "removeTrack"; index: number }
  | { type: "addMusic"; clip: MusicClip }
  | { type: "updateMusic"; clip: MusicClip }
  | { type: "removeMusic"; id: string }
  | { type: "setChapterTitle"; key: string; title: string }
  | { type: "setChapterMarks"; marks: ChapterMark[] }
  | { type: "addOverlay"; overlay: Overlay }
  | { type: "updateOverlay"; overlay: Overlay }
  | { type: "removeOverlay"; id: string }
  | { type: "batch"; ops: Op[]; label: string };

export interface AppError { code: string; message: string }

export interface BulkApproval { snapshot: Snapshot; suggestions: Suggestion[]; applied: number; skipped: string[] }
export interface AutoStep { step: "analysis" | "transcription" | "content" | "fumbles"; status: "done" | "skipped" | "failed" | "cancelled"; message: string }
export interface AutoReady { projectId: string; steps: AutoStep[] }
