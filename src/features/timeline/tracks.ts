import { toast } from "sonner";
import type { OverlayTrack, Timeline } from "@/ipc/types";
import { useEditor } from "@/stores/editor";

/** Backend timeline/model.rs MAX_TRACKS. */
export const MAX_TRACKS = 12;

/** Tracks shown: every named track, every used track, at least one. */
export function trackCount(t: Timeline | undefined): number {
  if (!t) return 1;
  const used = [...t.overlays.map((o) => o.track), ...(t.music ?? []).map((m) => m.track)].reduce((m, k) => Math.max(m, k + 1), 0);
  return Math.min(MAX_TRACKS, Math.max(1, t.tracks?.length ?? 0, used));
}

export function trackInfo(t: Timeline | undefined, i: number): OverlayTrack {
  const tr = t?.tracks?.[i];
  return { name: tr?.name || `Track ${i + 1}`, hidden: !!tr?.hidden, locked: !!tr?.locked };
}

/** Track settings for indices 0..n, keeping existing ones. */
function filled(t: Timeline, n: number): OverlayTrack[] {
  return Array.from({ length: n }, (_, i) => ({ name: t.tracks?.[i]?.name ?? "", hidden: !!t.tracks?.[i]?.hidden, locked: !!t.tracks?.[i]?.locked }));
}

export async function patchTrack(i: number, patch: Partial<OverlayTrack>) {
  const t = useEditor.getState().snapshot?.timeline;
  if (!t) return;
  const list = filled(t, Math.max(trackCount(t), i + 1));
  list[i] = { ...list[i], ...patch };
  await useEditor.getState().edit({ type: "setTracks", tracks: list });
}

export async function addTrack() {
  const t = useEditor.getState().snapshot?.timeline;
  if (!t) return;
  const n = trackCount(t);
  if (n >= MAX_TRACKS) {
    toast.warning(`At most ${MAX_TRACKS} tracks.`);
    return;
  }
  await useEditor.getState().edit({ type: "setTracks", tracks: [...filled(t, n), { name: "", hidden: false, locked: false }] });
}

export async function removeTrack(i: number) {
  const t = useEditor.getState().snapshot?.timeline;
  if (!t) return;
  if (t.overlays.some((o) => o.track === i) || (t.music ?? []).some((m) => m.track === i)) {
    toast.warning("Move or delete this track's clips first.");
    return;
  }
  // Make sure the backend knows about this track before removing it.
  if ((t.tracks?.length ?? 0) <= i) await useEditor.getState().edit({ type: "setTracks", tracks: filled(t, trackCount(t)) });
  await useEditor.getState().edit({ type: "removeTrack", index: i });
}

export const isLocked = (t: Timeline | undefined, i: number) => !!t?.tracks?.[i]?.locked;
