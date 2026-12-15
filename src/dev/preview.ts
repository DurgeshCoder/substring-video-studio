/**
 * Development-only UI preview: open http://localhost:1420/?preview in a normal
 * browser to look at the editor with sample data (no Tauri backend). Loaded
 * only by main.tsx under `import.meta.env.DEV`, so it never ships in a build.
 * Edits are refused here: this is for checking layout and styling, not behaviour.
 */
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type {
  AiStatus, Asset, ChapterView, ContentPack, EngineStatus, Layout, ProjectBundle, ProjectSummary, Settings, Snapshot, Suggestion, ToolStatus, Transcript,
} from "@/ipc/types";

const S = 1_000_000;
const now = new Date().toISOString();
const names = ["13.1 Spring Beans Intro.mp4", "13.2 Bean Scopes.mp4", "13.3 Prototype Demo.mp4"];
const durs = [610 * S, 845 * S, 520 * S];

const assets: Asset[] = names.map((n, i) => ({
  id: `A${i}`, projectId: "P1", path: `/Users/me/Lectures/${n}`, displayName: n, sizeBytes: 420_000_000 + i * 1e7, durationUs: durs[i],
  info: {
    container: "mov,mp4", durationUs: durs[i], videoCodec: "h264", width: 1920, height: 1080, fpsNum: 30, fpsDen: 1, variableFrameRate: false,
    pixFmt: "yuv420p", keyframeIntervalUs: 2 * S, audio: [{ audioIndex: 0, streamIndex: 1, codec: "aac", channels: 2, sampleRate: 48000, title: "Mic" }],
    chapters: [], sizeBytes: 420_000_000, previewNative: true,
  },
  partOrder: i, orderSource: "filename",
  analysis: { analysisVersion: "edge-1", levels: { noiseFloorDb: -52, speechDb: -21, thresholdDb: -40, reliable: true }, speechStartUs: 3 * S, speechEndUs: durs[i] - 4 * S, notes: [] },
  analysisStatus: "done", filmstrip: null, waveformPath: "w", previewPath: null, missing: false,
}));

function layout(): Layout {
  let t = 0;
  const parts = assets.map((a, i) => {
    const sin = 3 * S, sout = a.durationUs - 4 * S, len = sout - sin;
    const p = { partId: `p${i}`, assetId: a.id, sourceInUs: sin, sourceOutUs: sout, outStartUs: t, outEndUs: t + len, speed: 1, volume: 1, audioLeadFadeUs: 8000, audioTailFadeUs: 8000 };
    t += len;
    return p;
  });
  return {
    totalUs: t, parts,
    joins: parts.slice(1).map((p) => ({ kind: "crossfade" as const, requestedUs: 500_000, effectiveUs: 500_000, clamped: false, outStartUs: p.outStartUs, tightenedUs: 0, speechGapUs: 900_000, flashUs: 0 })),
    fadeIn: { videoUs: 1_000_000, audioUs: 1_000_000 }, fadeOut: { videoUs: 1_500_000, audioUs: 1_500_000 },
  };
}

const l = layout();
const snapshot: Snapshot = {
  projectId: "P1", seq: 4, label: "Approve 3 safe trim(s)", canUndo: true, canRedo: false, layout: l,
  timeline: {
    parts: l.parts.map((p) => ({ id: p.partId, assetId: p.assetId, sourceInUs: p.sourceInUs, sourceOutUs: p.sourceOutUs, assetDurationUs: assets.find((a) => a.id === p.assetId)!.durationUs, speed: 1, volume: 1 })),
    joins: l.joins.map(() => ({ kind: "crossfade" as const, durationUs: 500_000 })), fadeInUs: 1_000_000, fadeOutUs: 1_500_000,
    overlays: [{
      id: "o1", kind: "text", name: "Title", track: 0, startUs: 2 * S, endUs: 8 * S, x: 0.1, y: 0.75, w: 0.8, h: 0.12, opacity: 1,
      animIn: { kind: "fade", durationUs: 400_000 }, animOut: { kind: "fade", durationUs: 400_000 }, style: {}, text: "Spring Beans — Lecture 13", imagePath: null, rasterPath: null,
    }],
    joinPauseUs: 700_000, chapterTitles: {}, chapterMarks: [], tracks: [{ name: "Titles", hidden: false, locked: false }], music: [{ id: "m1", path: "/Music/calm-bed.mp3", name: "calm-bed.mp3", startUs: 3_000_000, sourceInUs: 0, durationUs: 240_000_000, assetDurationUs: 300_000_000, volume: 0.2, fadeInUs: 2_000_000, fadeOutUs: 3_000_000, track: 1 }],
  },
};

const sugg = (id: string, a: number, kind: Suggestion["kind"], s: number, e: number, reason: string, extra: Record<string, unknown> = {}, status: Suggestion["status"] = "pending"): Suggestion =>
  ({ id, assetId: `A${a}`, kind, startUs: s, endUs: e, reason, evidence: extra, needsReview: kind !== "trim_start" && kind !== "trim_end", status, createdAt: now });
const suggestions: Suggestion[] = [
  sugg("s1", 0, "trim_start", 0, 3 * S, "No speech before 3.0 s", {}, "approved"),
  sugg("s2", 1, "silent_gap", 120 * S, 131 * S, "11 s with no speech; screen mostly still"),
  sugg("s3", 1, "filler", 200 * S, 200.6 * S, "Filler word", { removedText: "umm", keptText: "" }),
  sugg("s4", 2, "retake", 61 * S, 66 * S, "You corrected yourself", { removedText: "Spring Boot ek programming language hai, sorry,", keptText: "Spring Boot ek framework hai" }),
  sugg("s5", 0, "repeat", 300 * S, 300.8 * S, "Repeated word", { removedText: "the the", keptText: "the" }),
];

const project: ProjectSummary = { id: "P1", name: "Lecture 13 — Spring Beans", createdAt: now, updatedAt: now, partCount: 3, sourceDurationUs: durs.reduce((a, b) => a + b), orderConfirmed: true, thumbPath: null };
const bundle: ProjectBundle = { project, assets, suggestions, snapshot, order: { ambiguous: false, reasons: [], confirmed: true }, protections: [] };

const settings: Settings = {
  general: { theme: localStorage.getItem("preview-theme") ?? "dark", uiScale: 1, autosaveSecs: 30 },
  editing: { fadeInMs: 1000, fadeOutMs: 1500, joinKind: "crossfade", joinMs: 500, joinPauseMs: 700, snapping: true, defaultFont: "Inter" },
  trim: { leadInMs: 300, tailMs: 600, minSpeechMs: 250, thresholdOffsetDb: 12, teachingAudioIndex: 0, webcamMasks: [] },
  gaps: { detect: true, minMs: 3600, padMs: 400, action: "speed", speed: 4 },
  export: { defaultDir: null, defaultPresetId: null, validateFullDecode: true },
  tools: { ffmpegPath: null, ffprobePath: null },
  transcription: { language: "auto", whisperPath: null, modelPath: null, vocabulary: "Spring Boot, BeanFactory", threads: 0, fillerWords: ["um", "uh"] },
  ai: { provider: "anthropic", model: "claude-opus-5-5", baseUrl: "http://localhost:11434", allowCloud: true, maxCostUsd: 1, timeoutSecs: 120 },
};

const tools: ToolStatus = { ffmpegPath: "/opt/homebrew/bin/ffmpeg", ffprobePath: "/opt/homebrew/bin/ffprobe", ffmpegVersion: "8.0", ffprobeVersion: "8.0", hasLibx264: true, hasVideotoolbox: true, hasHevcVideotoolbox: true, ok: true, message: "FFmpeg ready" };

const words = "Namaste doston aaj hum Spring beans ke baare mein padhenge. Bean ek object hai jise Spring container manage karta hai.".split(" ");
const transcript: Transcript = {
  assetId: "A0", engine: "whisper.cpp", model: "large-v3-turbo", language: "hi", configKey: "k", wordTiming: "dtw", notes: [], createdAt: now,
  words: words.map((w, i) => ({ id: `w${i}`, startUs: 3 * S + i * 400_000, endUs: 3 * S + i * 400_000 + 300_000, text: w, p: 0.9, unsupported: false })),
  segments: [{ id: "s0", startUs: 3 * S, endUs: 3 * S + words.length * 400_000, firstWord: 0, endWord: words.length }],
};

const content: ContentPack = {
  titles: ["Spring Beans Explained in Hindi | Scopes, Lifecycle & Demo", "Spring Bean Scopes: Singleton vs Prototype", "What is a Spring Bean? Complete Guide"],
  topics: [
    { id: "t1", assetId: "A0", sourceUs: 3 * S, startUs: 0, title: "What is a Spring bean" },
    { id: "t2", assetId: "A1", sourceUs: 5 * S, startUs: 605 * S, title: "Singleton vs prototype scope" },
    { id: "t3", assetId: "A2", sourceUs: 10 * S, startUs: 1440 * S, title: "Prototype scope live demo" },
  ],
  description: "In this lecture we learn what a Spring bean is, how the container manages it, and how bean scopes change its lifecycle.\n\nWe finish with a live demo comparing singleton and prototype beans.",
  tags: ["spring boot", "spring beans", "bean scope", "java", "hindi"], summary: "Spring beans, scopes and a live demo.",
  learningOutcomes: ["Explain what a Spring bean is", "Compare singleton and prototype scopes"],
  quiz: [{ question: "Default scope of a Spring bean?", options: ["prototype", "singleton", "request", "session"], answerIndex: 1, explanation: "Singleton is the default." }],
  chapters: [], provider: "anthropic", model: "claude-opus-5-5", generatedAt: now,
};

const chapters: ChapterView = {
  chapters: content.topics.map((t, i, a) => ({ key: `topic:${t.id}`, startUs: t.startUs, endUs: a[i + 1]?.startUs ?? l.totalUs, title: t.title, origin: "topic" as const, renamed: false })),
  youtubeOk: true, notes: [], totalUs: l.totalUs, youtubeText: "00:00 What is a Spring bean\n10:05 Singleton vs prototype scope\n24:00 Prototype scope live demo",
};

const ai: AiStatus = { provider: "anthropic", model: "claude-opus-5-5", cloud: true, hasKey: true, consent: true, ready: true, message: "Ready — transcript text (never audio or video) goes to anthropic; each run stops at $1.00.", priceKnown: true, priceInPerMtok: 4, priceOutPerMtok: 20, spentUsd: 0.12, inputTokens: 21000, outputTokens: 2400 };
const engine: EngineStatus = { ok: true, whisperPath: "/opt/homebrew/bin/whisper-cli", modelPath: "~/models/ggml-large-v3-turbo-q5_0.bin", modelName: "large-v3-turbo-q5_0", models: ["ggml-large-v3-turbo-q5_0.bin"], modelsDir: "~/models", wordTiming: "dtw", message: "Ready" };

function wave(n: number) {
  let s = "";
  for (let i = 0; i < n; i++) s += String.fromCharCode(Math.floor(40 + 120 * Math.abs(Math.sin(i / 37) * Math.cos(i / 11))));
  return btoa(s);
}

export function installPreview() {
  mockWindows("main");
  let saved: Settings = settings;
  mockIPC((cmd, args) => {
    switch (cmd) {
      case "get_settings": return saved;
      case "update_settings": saved = (args as { settings: Settings }).settings; return saved;
      case "check_tools": return tools;
      case "list_jobs": return [];
      case "list_projects": return [project, { ...project, id: "P2", name: "Lecture 12 — BeanFactory", partCount: 2 }];
      case "open_project": case "get_bundle": return bundle;
      case "get_waveform": return wave(40_000);
      case "get_chapters": return chapters;
      case "get_transcripts": return [transcript];
      case "transcription_status": return engine;
      case "ai_status": return ai;
      case "get_ai_content": return content;
      case "list_export_presets": return [{ id: "course", name: "Course (−16 LUFS)", config: {}, builtin: true }];
      case "estimate_export": return { durationUs: l.totalUs, width: 1920, height: 1080, estimatedBytes: 1.2e9, freeBytes: 2e11, destExists: false, encoderNote: null };
      case "app_paths": return { dataDir: "~/Library/Application Support/com.lcwd.studio", cacheDir: "~/Library/Caches/com.lcwd.studio" };
      case "list_ollama_models": return ["qwen3.5:2b"];
      case "get_caption_cues": return [];
      default:
        if (cmd.startsWith("plugin:")) return null;
        throw { code: "preview", message: `Preview mode: "${cmd}" is not available` };
    }
  }, { shouldMockEvents: true });
}
