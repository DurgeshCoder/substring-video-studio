import { create } from "zustand";
import { toast } from "sonner";
import { api } from "@/ipc/api";
import type { AppError, Asset, JoinKind, Op, Overlay, OrderInfo, ProjectBundle, ProjectSummary, Protection, Snapshot, Suggestion } from "@/ipc/types";
import { errorMessage } from "@/lib/utils";

export type Selection =
  | { type: "part"; id: string }
  | { type: "join"; index: number }
  | { type: "overlay"; id: string }
  | { type: "music"; id: string }
  | null;

/** Preview playback speeds (review faster; the export is not affected). */
export const PREVIEW_RATES = [1, 1.25, 1.5, 2] as const;

export type LeftTab = "media" | "overlays" | "transitions" | "review" | "chapters" | "transcript" | "ai";
export type Tool = "select" | "blade";

interface EditorStore {
  project: ProjectSummary | null;
  assets: Asset[];
  suggestions: Suggestion[];
  protections: Protection[];
  snapshot: Snapshot | null;
  order: OrderInfo | null;
  loading: boolean;
  selection: Selection;
  playheadUs: number;
  playing: boolean;
  pxPerSec: number;
  leftTab: LeftTab;
  tool: Tool;
  snapping: boolean;
  /** Preview playback speed (1–2×); the export is not affected. */
  previewRate: number;
  setPreviewRate: (r: number) => void;
  inUs: number | null;
  outUs: number | null;
  showLeft: boolean;
  showRight: boolean;
  showTimeline: boolean;
  /** Overlay copied with ⌘C / ⌘X (pasted at the playhead with ⌘V). */
  clipboard: Overlay | null;
  /** Last transition the creator picked (⇧T applies it). */
  lastJoin: { kind: JoinKind; durationUs: number } | null;
  /** Output time where the current playback started (⌃⌥Space returns there). */
  playStartUs: number;
  /** Visible timeline width in px (for zoom to fit). */
  timelineViewW: number;
  shortcutsOpen: boolean;
  /** Immediate preview rasters while a text edit is being committed. */
  draftRasters: Record<string, string>;
  waveforms: Record<string, Uint8Array>;
  sourceMode: string | null; // asset id previewed in source mode

  load: (projectId: string) => Promise<void>;
  applyBundle: (b: ProjectBundle) => void;
  refresh: () => Promise<void>;
  edit: (op: Op) => Promise<boolean>;
  undo: () => Promise<void>;
  redo: () => Promise<void>;
  resolve: (id: string, approve: boolean) => Promise<void>;
  approveAll: () => Promise<void>;
  /** Approves the listed pending suggestions together (one undo step; protected ones stay pending). */
  approvePauses: (ids: string[]) => Promise<void>;
  /** Protects what the In → Out range shows (suggestions there can no longer be applied). */
  protectInOut: (reason: string) => Promise<boolean>;
  removeProtection: (id: string) => Promise<void>;
  importPaths: (paths: string[]) => Promise<void>;
  setSelection: (s: Selection) => void;
  setPlayhead: (us: number) => void;
  setPlaying: (p: boolean) => void;
  setZoom: (pxPerSec: number) => void;
  setLeftTab: (t: LeftTab) => void;
  setTool: (t: Tool) => void;
  setSnapping: (v: boolean) => void;
  setInOut: (inUs: number | null, outUs: number | null) => void;
  togglePanel: (which: "left" | "right" | "timeline") => void;
  setClipboard: (o: Overlay | null) => void;
  setTimelineViewW: (w: number) => void;
  setShortcutsOpen: (v: boolean) => void;
  /** Zooms the timeline so [fromUs, toUs) fills the visible width. */
  zoomToRange: (fromUs: number, toUs: number) => void;
  setDraftRaster: (id: string, dataUrl: string | null) => void;
  ensureWaveform: (assetId: string) => Promise<void>;
  setSourceMode: (assetId: string | null) => void;
  reset: () => void;
}

const initial = {
  project: null, assets: [], suggestions: [], protections: [] as Protection[], snapshot: null, order: null, loading: false, selection: null as Selection,
  playheadUs: 0, playing: false, pxPerSec: 1, leftTab: "media" as LeftTab, tool: "select" as Tool, snapping: true, previewRate: 1,
  inUs: null, outUs: null, showLeft: true, showRight: true, draftRasters: {}, waveforms: {}, sourceMode: null,
  showTimeline: true, clipboard: null as Overlay | null, lastJoin: null as { kind: JoinKind; durationUs: number } | null,
  playStartUs: 0, timelineViewW: 1200, shortcutsOpen: false,
};

function isStale(e: unknown) {
  return typeof e === "object" && e !== null && (e as AppError).code === "STALE_REVISION";
}

export const useEditor = create<EditorStore>((set, get) => ({
  ...initial,

  load: async (projectId) => {
    set({ ...initial, loading: true });
    try {
      const b = await api.openProject(projectId);
      get().applyBundle(b);
      // Fit timeline on first load.
      const total = b.snapshot.layout.totalUs / 1e6;
      if (total > 0) set({ pxPerSec: Math.max(0.2, Math.min(120, 1100 / total)) });
    } catch (e) {
      toast.error(`Could not open project: ${errorMessage(e)}`);
    } finally {
      set({ loading: false });
    }
  },

  applyBundle: (b) => {
    set({ project: b.project, assets: b.assets, suggestions: b.suggestions, snapshot: b.snapshot, order: b.order, protections: b.protections ?? [] });
    b.assets.forEach((a) => {
      if (a.waveformPath && !get().waveforms[a.id]) void get().ensureWaveform(a.id);
    });
  },

  refresh: async () => {
    const p = get().project;
    if (!p) return;
    try {
      get().applyBundle(await api.getBundle(p.id));
    } catch (e) {
      toast.error(errorMessage(e));
    }
  },

  edit: async (op) => {
    const { snapshot, project } = get();
    if (!snapshot || !project) return false;
    try {
      const s = await api.applyEdit(project.id, snapshot.seq, op);
      set({ snapshot: s });
      if ((op.type === "setJoin" || op.type === "setAllJoins") && op.kind !== "cut") set({ lastJoin: { kind: op.kind, durationUs: op.durationUs } });
      return true;
    } catch (e) {
      if (isStale(e)) {
        await get().refresh();
        toast.warning("The project changed — reloaded. Please repeat the edit.");
      } else toast.error(errorMessage(e));
      return false;
    }
  },

  undo: async () => {
    const p = get().project;
    if (!p || !get().snapshot?.canUndo) return;
    const s = await api.undo(p.id);
    set({ snapshot: s });
    await get().refresh();
  },
  redo: async () => {
    const p = get().project;
    if (!p || !get().snapshot?.canRedo) return;
    const s = await api.redo(p.id);
    set({ snapshot: s });
    await get().refresh();
  },

  resolve: async (id, approve) => {
    const { project, snapshot } = get();
    if (!project || !snapshot) return;
    try {
      const r = await api.resolveSuggestion(project.id, id, approve, snapshot.seq);
      set({ snapshot: r.snapshot, suggestions: r.suggestions });
    } catch (e) {
      if (isStale(e)) await get().refresh();
      toast.error(errorMessage(e));
    }
  },

  approveAll: async () => {
    const { project, snapshot } = get();
    if (!project || !snapshot) return;
    try {
      const r = await api.approveAllSafe(project.id, snapshot.seq);
      set({ snapshot: r.snapshot, suggestions: r.suggestions });
      toast.success("Safe trims approved. Items that need review were left for you.");
    } catch (e) {
      if (isStale(e)) await get().refresh();
      toast.error(errorMessage(e));
    }
  },

  protectInOut: async (reason) => {
    const { project, inUs, outUs } = get();
    if (!project || inUs === null || outUs === null || outUs <= inUs) return false;
    try {
      set({ protections: await api.protectRange(project.id, inUs, outUs, reason) });
      toast.success("Protected. Suggestions in this range will be kept.");
      return true;
    } catch (e) {
      toast.error(errorMessage(e));
      return false;
    }
  },

  removeProtection: async (id) => {
    const p = get().project;
    if (!p) return;
    try {
      set({ protections: await api.removeProtection(p.id, id) });
    } catch (e) {
      toast.error(errorMessage(e));
    }
  },

  approvePauses: async (ids) => {
    const { project, snapshot } = get();
    if (!project || !snapshot || ids.length === 0) return;
    try {
      const r = await api.approveSuggestions(project.id, ids, snapshot.seq);
      set({ snapshot: r.snapshot, suggestions: r.suggestions });
      if (r.applied) toast.success(`${r.applied} edit(s) applied as one step. Undo (⌘Z) reverts them together.`);
      if (r.skipped.length) toast.warning(`${r.skipped.length} kept for you to check:\n${r.skipped.slice(0, 3).join("\n")}`, { duration: 9000 });
    } catch (e) {
      if (isStale(e)) await get().refresh();
      toast.error(errorMessage(e));
    }
  },

  importPaths: async (paths) => {
    const p = get().project;
    if (!p || paths.length === 0) return;
    const t = toast.loading(`Importing ${paths.length} file(s)…`);
    try {
      const r = await api.importMedia(p.id, paths);
      get().applyBundle(r.bundle);
      const total = r.bundle.snapshot.layout.totalUs / 1e6;
      if (total > 0) set({ pxPerSec: Math.max(0.2, Math.min(120, 1100 / total)) });
      toast.dismiss(t);
      if (r.errors.length) toast.warning(r.errors.join("\n"), { duration: 8000 });
      else toast.success("Imported. Analyzing silent starts and ends…");
    } catch (e) {
      toast.dismiss(t);
      toast.error(errorMessage(e));
    }
  },

  setSelection: (selection) => set({ selection }),
  setPlayhead: (us) => {
    const total = get().snapshot?.layout.totalUs ?? 0;
    set({ playheadUs: Math.max(0, Math.min(us, Math.max(0, total - 1))) });
  },
  setPlaying: (playing) => set(playing && !get().playing ? { playing, playStartUs: get().playheadUs } : { playing }),
  setZoom: (pxPerSec) => set({ pxPerSec: Math.max(0.05, Math.min(400, pxPerSec)) }),
  setLeftTab: (leftTab) => set({ leftTab, showLeft: true }),
  setTool: (tool) => set({ tool }),
  setSnapping: (snapping) => set({ snapping }),
  setPreviewRate: (r) => set({ previewRate: Math.min(2, Math.max(1, r)) }),
  setInOut: (inUs, outUs) => set({ inUs, outUs }),
  togglePanel: (w) => (w === "left" ? set({ showLeft: !get().showLeft }) : w === "right" ? set({ showRight: !get().showRight }) : set({ showTimeline: !get().showTimeline })),
  setClipboard: (clipboard) => set({ clipboard }),
  setTimelineViewW: (timelineViewW) => set({ timelineViewW }),
  setShortcutsOpen: (shortcutsOpen) => set({ shortcutsOpen }),
  zoomToRange: (fromUs, toUs) => {
    const span = Math.max(100_000, toUs - fromUs) / 1e6;
    get().setZoom(Math.max(1, get().timelineViewW - 60) / span);
    window.dispatchEvent(new CustomEvent("lcwd:scroll-to", { detail: fromUs }));
  },
  setDraftRaster: (id, url) => {
    const d = { ...get().draftRasters };
    if (url) d[id] = url;
    else delete d[id];
    set({ draftRasters: d });
  },
  ensureWaveform: async (assetId) => {
    try {
      const b64 = await api.getWaveform(assetId);
      const bin = atob(b64);
      const arr = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) arr[i] = bin.charCodeAt(i);
      set({ waveforms: { ...get().waveforms, [assetId]: arr } });
    } catch {
      /* not ready yet */
    }
  },
  setSourceMode: (sourceMode) => set({ sourceMode, playing: false }),
  reset: () => set({ ...initial }),
}));

/** Frame rate of the first part (used for timecode and frame stepping). */
/** Output frame rate (first part's source rate; 30 when unknown). */
export function fpsOf(s: Pick<EditorStore, "snapshot" | "assets">): number {
  const first = s.snapshot?.timeline.parts[0];
  const a = first ? s.assets.find((x) => x.id === first.assetId) : undefined;
  return a && a.info.fpsDen ? a.info.fpsNum / a.info.fpsDen : 30;
}

export function useFps(): number {
  return useEditor(fpsOf);
}

/** Rounds an output time to the nearest frame start. */
export function snapToFrame(us: number, fps: number): number {
  const f = 1e6 / (fps || 30);
  return Math.round(Math.round(us / f) * f);
}

/** Output frame size (first part's source size). */
export function useFrameSize(): { w: number; h: number } {
  const first = useEditor((s) => s.snapshot?.timeline.parts[0]?.assetId);
  const asset = useEditor((s) => s.assets.find((a) => a.id === first));
  return { w: asset?.info.width || 1920, h: asset?.info.height || 1080 };
}
