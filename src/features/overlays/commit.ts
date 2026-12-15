import { toast } from "sonner";
import { api, fileSrc } from "@/ipc/api";
import type { Overlay, Timeline } from "@/ipc/types";
import { MAX_TRACKS } from "@/features/timeline/tracks";
import { rasterizeImage, rasterizeText } from "@/lib/raster";
import { errorMessage } from "@/lib/utils";
import { useEditor } from "@/stores/editor";

export function frameSize() {
  const s = useEditor.getState();
  const first = s.snapshot?.timeline.parts[0];
  const a = first ? s.assets.find((x) => x.id === first.assetId) : undefined;
  return { w: a?.info.width || 1920, h: a?.info.height || 1080 };
}

/** Re-rasterizes an overlay and returns it with a fresh rasterPath (and auto-grown height for text). */
export async function withRaster(o: Overlay, projectId: string): Promise<Overlay> {
  const { w, h } = frameSize();
  const r = o.kind === "text" ? await rasterizeText(o, w, h) : await rasterizeImage(o, fileSrc(o.imagePath), w, h);
  useEditor.getState().setDraftRaster(o.id, r.dataUrl);
  const path = await api.saveOverlayRaster(projectId, o.id, r.base64);
  const next = { ...o, rasterPath: path };
  if (o.kind === "text" && r.neededH > o.h + 1e-4) next.h = Math.min(1 - o.y, r.neededH);
  return next;
}

/** Whether a change to an overlay requires a new raster (content or size, not position/time). */
export function needsRaster(prev: Overlay | undefined, next: Overlay): boolean {
  if (next.kind === "video") return false; // plays the clip itself
  if (!prev || !next.rasterPath) return true;
  const fw = frameSize();
  const px = (v: number, d: number) => Math.round(v * d);
  return (
    prev.text !== next.text ||
    prev.imagePath !== next.imagePath ||
    JSON.stringify(prev.style) !== JSON.stringify(next.style) ||
    px(prev.w, fw.w) !== px(next.w, fw.w) ||
    px(prev.h, fw.h) !== px(next.h, fw.h)
  );
}

export async function addOverlay(o: Overlay): Promise<boolean> {
  const s = useEditor.getState();
  if (!s.project) return false;
  try {
    const withR = o.kind === "video" ? o : await withRaster(o, s.project.id);
    const ok = await s.edit({ type: "addOverlay", overlay: withR });
    if (ok) s.setSelection({ type: "overlay", id: o.id });
    return ok;
  } catch (e) {
    toast.error(`Overlay failed: ${errorMessage(e)}`);
    return false;
  }
}

export async function updateOverlay(next: Overlay): Promise<boolean> {
  const s = useEditor.getState();
  if (!s.project || !s.snapshot) return false;
  const prev = s.snapshot.timeline.overlays.find((x) => x.id === next.id);
  try {
    const o = needsRaster(prev, next) ? await withRaster(next, s.project.id) : next;
    return await s.edit({ type: "updateOverlay", overlay: o });
  } catch (e) {
    toast.error(`Overlay update failed: ${errorMessage(e)}`);
    return false;
  }
}

export async function removeOverlay(id: string) {
  const s = useEditor.getState();
  if (await s.edit({ type: "removeOverlay", id })) {
    s.setDraftRaster(id, null);
    if (s.selection?.type === "overlay" && s.selection.id === id) s.setSelection(null);
  }
}

/** Lowest track with nothing (overlay, video clip or audio) in [start, end); a new track if all are busy. */
export function freeTrack(t: Timeline, startUs: number, endUs: number, ignoreId?: string): number {
  const busy = (k: number) =>
    t.overlays.some((o) => o.id !== ignoreId && o.track === k && o.startUs < endUs && startUs < o.endUs) ||
    (t.music ?? []).some((m) => m.id !== ignoreId && m.track === k && m.startUs < endUs && startUs < m.startUs + m.durationUs);
  for (let k = 0; k < MAX_TRACKS; k++) if (!busy(k)) return k;
  return 0;
}
