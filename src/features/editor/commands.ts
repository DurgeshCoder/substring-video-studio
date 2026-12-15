/**
 * What each keyboard shortcut does. Every command maps to a real, undoable
 * edit or a view change; shortcuts for features that do not exist yet are not
 * registered (no fake behaviour).
 */
import { getCurrentWindow } from "@tauri-apps/api/window";
import { toast } from "sonner";
import type { ShortcutId } from "@/lib/shortcuts";
import { TEXT_TEMPLATES, textOverlayFromTemplate } from "@/lib/templates";
import { uid } from "@/lib/utils";
import { useApp } from "@/stores/app";
import { PREVIEW_RATES, useEditor } from "@/stores/editor";
import { addMusicFromDialog } from "@/features/music/music";
import { addClipFromDialog } from "@/features/overlays/clip";
import { addOverlay, freeTrack, removeOverlay } from "@/features/overlays/commit";
import { deleteSelection, duplicatePart, splitAtPlayhead } from "@/features/timeline/actions";
import { jumpBoundary } from "@/features/player/Transport";
import { pickAndImport } from "@/features/media/MediaPanel";
import { UI_ZOOM_STEP, asTheme, resolvedTheme } from "@/lib/appearance";

const ed = () => useEditor.getState();

function fps(): number {
  const s = ed();
  const first = s.snapshot?.timeline.parts[0];
  const a = first ? s.assets.find((x) => x.id === first.assetId) : undefined;
  return a && a.info.fpsDen ? a.info.fpsNum / a.info.fpsDen : 30;
}

export const step = (us: number) => {
  const s = ed();
  if (s.playing) s.setPlaying(false);
  s.setPlayhead(s.playheadUs + us);
};
export const stepFrames = (n: number) => step((n * 1e6) / fps());

function selectedOverlay() {
  const s = ed();
  const sel = s.selection;
  return sel?.type === "overlay" ? s.snapshot?.timeline.overlays.find((o) => o.id === sel.id) : undefined;
}

/** Pastes a copy of an overlay starting at `startUs` (fresh id, re-rasterized). */
async function pasteOverlayAt(startUs: number) {
  const s = ed();
  const src = s.clipboard;
  const snap = s.snapshot;
  if (!src || !snap) {
    toast("Nothing to paste. Select an overlay and press ⌘C first.");
    return;
  }
  const total = snap.layout.totalUs;
  const len = src.endUs - src.startUs;
  const start = Math.max(0, Math.min(Math.round(startUs), total - Math.min(len, total)));
  const end = Math.min(total, start + len);
  const o = { ...src, id: uid(), startUs: start, endUs: end, rasterPath: null, track: freeTrack(snap.timeline, start, end) };
  await addOverlay(o);
}

function nearestJoinIndex(): number | null {
  const s = ed();
  const joins = s.snapshot?.layout.joins ?? [];
  if (s.selection?.type === "join") return s.selection.index;
  if (!joins.length) return null;
  let best = 0;
  joins.forEach((j, i) => {
    if (Math.abs(j.outStartUs - s.playheadUs) < Math.abs(joins[best].outStartUs - s.playheadUs)) best = i;
  });
  return best;
}

async function addAnnotation() {
  const s = ed();
  const snap = s.snapshot;
  if (!snap || snap.timeline.parts.length === 0) return;
  const t = TEXT_TEMPLATES.find((x) => x.id === "callout") ?? TEXT_TEMPLATES[0];
  const start = Math.min(s.playheadUs, Math.max(0, snap.layout.totalUs - 500_000));
  const o = textOverlayFromTemplate(t, uid(), start, 0, useApp.getState().settings?.editing.defaultFont);
  o.endUs = Math.min(snap.layout.totalUs, o.endUs);
  o.track = freeTrack(snap.timeline, o.startUs, o.endUs);
  await addOverlay(o);
}

async function toggleFullScreen() {
  try {
    const w = getCurrentWindow();
    await w.setFullscreen(!(await w.isFullscreen()));
  } catch {
    toast("Use the green window button for full screen.");
  }
}

/** Commands that only make sense inside an open project. */
const EDITOR_ONLY = new Set<ShortcutId>([
  "playPause", "returnPlayhead", "stop", "stepBack", "stepForward", "stepBackSec", "stepForwardSec", "prevClip", "nextClip",
  "toStart", "toEnd", "markIn", "markOut", "clearInOut", "split", "splitAll", "delete", "rippleDelete", "cut", "copy", "paste",
  "duplicate", "undo", "redo", "deselect", "addTransition", "addAnnotation", "snapping", "selectTool", "bladeTool", "zoomIn",
  "zoomOut", "zoomFit", "zoomMax", "zoomSelection", "toolsPanel", "propertiesPanel", "timelinePanel", "tabMedia", "tabLibrary",
  "tabAnnotations", "tabTransitions", "tabAnimations", "importMedia", "save", "export",
]);

/** Runs a shortcut command. Returns false when it does not apply here (the key is then left alone). */
export function runCommand(id: ShortcutId): boolean {
  const app = useApp.getState();
  const inEditor = app.route === "editor" && !!ed().project;
  if (EDITOR_ONLY.has(id) && !inEditor) return false;
  const s = ed();
  const total = s.snapshot?.layout.totalUs ?? 0;
  switch (id) {
    case "playPause": s.setPlaying(!s.playing); return true;
    case "returnPlayhead": s.setPlaying(false); s.setPlayhead(s.playStartUs); return true;
    case "stop": s.setPlaying(false); return true;
    case "stepBack": stepFrames(-1); return true;
    case "stepForward": stepFrames(1); return true;
    case "stepBackSec": step(-1e6); return true;
    case "stepForwardSec": step(1e6); return true;
    case "prevClip": jumpBoundary(-1); return true;
    case "nextClip": jumpBoundary(1); return true;
    case "toStart": s.setPlayhead(0); return true;
    case "toEnd": s.setPlayhead(total); return true;
    case "markIn": s.setInOut(s.playheadUs, s.outUs !== null && s.outUs > s.playheadUs ? s.outUs : null); return true;
    case "markOut": s.setInOut(s.inUs !== null && s.inUs < s.playheadUs ? s.inUs : null, s.playheadUs); return true;
    case "clearInOut": s.setInOut(null, null); return true;
    case "split": case "splitAll": void splitAtPlayhead(); return true;
    case "delete": case "rippleDelete": void deleteSelection(); return true;
    case "copy": {
      const o = selectedOverlay();
      if (!o) return false; // let the system copy text etc.
      s.setClipboard(o);
      toast.success(`Copied “${o.name}”`);
      return true;
    }
    case "cut": {
      const o = selectedOverlay();
      if (!o) return false;
      s.setClipboard(o);
      void removeOverlay(o.id);
      return true;
    }
    case "paste": void pasteOverlayAt(s.playheadUs); return true;
    case "previewFaster":
    case "previewSlower": {
      const r = s.previewRate;
      const i = PREVIEW_RATES.findIndex((x) => x >= r - 1e-6);
      const next = PREVIEW_RATES[Math.max(0, Math.min(PREVIEW_RATES.length - 1, (i < 0 ? 0 : i) + (id === "previewFaster" ? 1 : -1)))];
      s.setPreviewRate(next);
      toast(`Preview speed ${next}×`, { id: "preview-rate", description: next === 1 ? undefined : "Only the preview plays faster — the export is unchanged." });
      return true;
    }
    case "addMusic": void addMusicFromDialog(); return true;
    case "addClip": void addClipFromDialog(); return true;
    case "duplicate": {
      if (s.selection?.type === "part") { void duplicatePart(s.selection.id); return true; }
      const o = selectedOverlay();
      if (!o) return false;
      s.setClipboard(o);
      void pasteOverlayAt(o.endUs);
      return true;
    }
    case "undo": void s.undo(); return true;
    case "redo": void s.redo(); return true;
    case "deselect": s.setSelection(null); s.setSourceMode(null); return true;
    case "addTransition": {
      const i = nearestJoinIndex();
      if (i === null) { toast("There is no join between parts yet."); return true; }
      const settings = app.settings?.editing;
      const last = s.lastJoin ?? (settings && settings.joinKind !== "cut" ? { kind: settings.joinKind, durationUs: settings.joinMs * 1000 } : { kind: "crossfade" as const, durationUs: 400_000 });
      void s.edit({ type: "setJoin", index: i, kind: last.kind, durationUs: last.durationUs }).then((ok) => ok && s.setSelection({ type: "join", index: i }));
      return true;
    }
    case "addAnnotation": void addAnnotation(); return true;
    case "snapping": s.setSnapping(!s.snapping); toast(`Snapping ${!s.snapping ? "on" : "off"}`, { duration: 1200 }); return true;
    case "selectTool": s.setTool("select"); return true;
    case "bladeTool": s.setTool("blade"); return true;
    case "zoomIn": s.setZoom(s.pxPerSec * 1.5); return true;
    case "zoomOut": s.setZoom(s.pxPerSec / 1.5); return true;
    case "zoomFit": if (total > 0) s.zoomToRange(0, total); return true;
    case "zoomMax": s.setZoom(400); window.dispatchEvent(new CustomEvent("lcwd:scroll-to", { detail: Math.max(0, s.playheadUs - 1e6) })); return true;
    case "zoomSelection":
      if (s.inUs !== null && s.outUs !== null && s.outUs > s.inUs) s.zoomToRange(s.inUs, s.outUs);
      else toast("Set a selection first: I at the start, O at the end.");
      return true;
    case "toolsPanel": s.togglePanel("left"); return true;
    case "propertiesPanel": s.togglePanel("right"); return true;
    case "timelinePanel": s.togglePanel("timeline"); return true;
    case "tabMedia": s.setLeftTab("media"); return true;
    case "tabLibrary": case "tabAnnotations": s.setLeftTab("overlays"); return true;
    case "tabTransitions": case "tabAnimations": s.setLeftTab("transitions"); return true;
    case "importMedia": void pickAndImport(); return true;
    case "newProject": app.closeProject(); app.requestNewProject(); return true;
    case "home": if (app.route === "editor") app.closeProject(); else app.go("home"); return true;
    case "save": toast.success("All changes are saved automatically (every edit is a saved revision)."); return true;
    case "export": if (total > 0) app.setExportOpen(true); return true;
    case "settings": app.go("settings"); return true;
    case "fullScreen": void toggleFullScreen(); return true;
    case "shortcuts": s.setShortcutsOpen(!s.shortcutsOpen); return true;
    case "uiZoomIn": app.setUiZoom((app.settings?.general.uiScale ?? 1) + UI_ZOOM_STEP); return true;
    case "uiZoomOut": app.setUiZoom((app.settings?.general.uiScale ?? 1) - UI_ZOOM_STEP); return true;
    case "uiZoomReset": app.setUiZoom(1); return true;
    case "toggleTheme": {
      const next = resolvedTheme(asTheme(app.settings?.general.theme)) === "dark" ? "light" : "dark";
      app.setTheme(next);
      return true;
    }
    default: return false;
  }
}
