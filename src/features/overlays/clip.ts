import { open } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import { api } from "@/ipc/api";
import type { ClipInfo, Layout, Overlay } from "@/ipc/types";
import { errorMessage, uid } from "@/lib/utils";
import { useEditor } from "@/stores/editor";
import { addOverlay, freeTrack } from "./commit";

/** Backend timeline/model.rs CLIP_VIDEO_EXTS (play directly in the preview). */
export const CLIP_EXTS = ["mp4", "mov", "m4v", "webm"];
export const MIN_CLIP_US = 200_000;

/** Picture-in-picture box for a clip: 36% of the frame width, bottom-right, clip aspect kept. */
export function clipBox(clip: { width: number; height: number }, frame: { w: number; h: number }) {
  let w = 0.36;
  let h = (w * (frame.w / frame.h) * clip.height) / clip.width;
  if (h > 0.6) { w *= 0.6 / h; h = 0.6; }
  return { x: 1 - w - 0.03, y: 1 - h - 0.05, w, h };
}

/** A video clip overlay at `startUs`, as long as the clip (or until `totalUs`). */
export function clipOverlay(id: string, info: ClipInfo, startUs: number, totalUs: number, track: number, frame: { w: number; h: number }): Overlay {
  const endUs = Math.min(startUs + info.durationUs, totalUs);
  const fade = (ms: number) => ({ kind: "fade" as const, durationUs: Math.min(ms * 1000, Math.floor((endUs - startUs) / 4)) });
  return {
    id, kind: "video", name: info.name, track, startUs, endUs, ...clipBox(info, frame), opacity: 1,
    animIn: fade(300), animOut: fade(300), style: {}, text: null, imagePath: null, rasterPath: null,
    // B-roll is muted by default so it never covers the lecture voice.
    clip: { path: info.path, sourceInUs: 0, mediaDurationUs: info.durationUs, volume: 0, hasAudio: info.hasAudio },
  };
}

/**
 * Moves a clip's start (or end) edge. The start edge keeps the picture in
 * place in time: playback starts later/earlier in the file, as in compile.rs.
 */
export function trimClip(o: Overlay, edge: "start" | "end", toUs: number, totalUs: number): Overlay {
  const c = o.clip;
  if (!c) return o;
  if (edge === "start") {
    const lo = Math.max(o.startUs - c.sourceInUs, 0);
    const s = Math.round(Math.min(o.endUs - MIN_CLIP_US, Math.max(lo, toUs)));
    return { ...o, startUs: s, clip: { ...c, sourceInUs: c.sourceInUs + (s - o.startUs) } };
  }
  const hi = Math.min(totalUs, o.startUs + (c.mediaDurationUs - c.sourceInUs));
  return { ...o, endUs: Math.round(Math.max(o.startUs + MIN_CLIP_US, Math.min(hi, toUs))) };
}

/** Gain of a clip's own audio at t: volume × lecture audio fades (compile.rs). */
export function clipGainAt(o: Overlay, tUs: number, layout: Layout | undefined): number {
  const c = o.clip;
  if (!c || !c.hasAudio || tUs < o.startUs || tUs >= o.endUs) return 0;
  const total = layout?.totalUs ?? Infinity;
  let g = c.volume;
  const lin = layout?.fadeIn.audioUs ?? 0;
  const lout = layout?.fadeOut.audioUs ?? 0;
  if (lin > 0 && tUs < lin) g *= tUs / lin;
  if (lout > 0 && tUs > total - lout) g *= Math.max(0, (total - tUs) / lout);
  return Math.max(0, g);
}

function frame() {
  const s = useEditor.getState();
  const first = s.snapshot?.timeline.parts[0];
  const a = first ? s.assets.find((x) => x.id === first.assetId) : undefined;
  return { w: a?.info.width || 1920, h: a?.info.height || 1080 };
}

/** Picks a video file and places it on a free track (or `track`) at `atUs` (default: playhead). */
export async function addClipFromDialog(atUs?: number, track?: number) {
  const s = useEditor.getState();
  const snap = s.snapshot;
  if (!snap || snap.timeline.parts.length === 0) {
    toast.warning("Import the recorded parts first.");
    return;
  }
  const sel = await open({ multiple: false, title: "Choose a video clip (B-roll, picture-in-picture)", filters: [{ name: "Video", extensions: CLIP_EXTS }] });
  if (typeof sel !== "string") return;
  try {
    const info = await api.probeClip(sel);
    const total = snap.layout.totalUs;
    const start = Math.round(Math.max(0, Math.min(atUs ?? s.playheadUs, total - MIN_CLIP_US)));
    const end = Math.min(start + info.durationUs, total);
    const o = clipOverlay(uid(), info, start, total, track ?? freeTrack(snap.timeline, start, end), frame());
    if (await addOverlay(o)) {
      toast(info.hasAudio ? "Clip added muted — raise “Clip audio” in Properties to hear it." : "Clip added.");
    }
  } catch (e) {
    toast.error(errorMessage(e));
  }
}
