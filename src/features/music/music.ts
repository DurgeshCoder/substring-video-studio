import { open } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import { api } from "@/ipc/api";
import type { Layout, MusicClip } from "@/ipc/types";
import { errorMessage, uid } from "@/lib/utils";
import { useEditor } from "@/stores/editor";
import { freeTrack } from "@/features/overlays/commit";

/** Backend timeline/model.rs MUSIC_EXTS. */
export const MUSIC_EXTS = ["mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "aif", "aiff"];
export const MIN_MUSIC_US = 200_000;
/** Background music sits well under the voice by default (−14 dB). */
export const DEFAULT_MUSIC_VOLUME = 0.2;

/** Picks an audio file and places it on a free track (or `track`) at `atUs` (default: playhead). */
export async function addMusicFromDialog(atUs?: number, track?: number) {
  const sel = await open({ multiple: false, title: "Choose music or a sound", filters: [{ name: "Audio", extensions: MUSIC_EXTS }] });
  if (typeof sel !== "string") return;
  const s = useEditor.getState();
  const total = s.snapshot?.layout.totalUs ?? 0;
  try {
    const info = await api.probeMusic(sel);
    const start = Math.max(0, Math.min(atUs ?? s.playheadUs, Math.max(0, total - MIN_MUSIC_US)));
    const durationUs = Math.max(MIN_MUSIC_US, Math.min(info.durationUs, total > 0 ? total - start : info.durationUs));
    const clip: MusicClip = {
      id: uid(), path: info.path, name: info.name, startUs: Math.round(start), sourceInUs: 0,
      durationUs: Math.round(Math.min(durationUs, info.durationUs)), assetDurationUs: info.durationUs,
      volume: DEFAULT_MUSIC_VOLUME, fadeInUs: Math.min(2_000_000, Math.floor(durationUs / 4)), fadeOutUs: Math.min(3_000_000, Math.floor(durationUs / 4)),
      track: 0,
    };
    const tl = s.snapshot?.timeline;
    clip.track = track ?? (tl ? freeTrack(tl, clip.startUs, clip.startUs + clip.durationUs) : 0);
    if (await s.edit({ type: "addMusic", clip })) {
      s.setSelection({ type: "music", id: clip.id });
      if (info.durationUs < total - start) toast("Music is shorter than the lecture. Add it again to continue, or move it.");
    }
  } catch (e) {
    toast.error(errorMessage(e));
  }
}

/** Keeps fades inside the clip (backend rule: fade in + fade out ≤ duration). */
export function fitFades(c: MusicClip): MusicClip {
  const fi = Math.min(c.fadeInUs, c.durationUs);
  return { ...c, fadeInUs: fi, fadeOutUs: Math.min(c.fadeOutUs, c.durationUs - fi) };
}

export const updateMusic = (c: MusicClip) => useEditor.getState().edit({ type: "updateMusic", clip: fitFades(c) });

export async function removeMusic(id: string) {
  const s = useEditor.getState();
  if (await s.edit({ type: "removeMusic", id })) {
    if (s.selection?.type === "music" && s.selection.id === id) s.setSelection(null);
  }
}

/**
 * Gain of a music clip at output time t: volume × clip fades × lecture audio
 * fades. Mirrors compile.rs (afade is linear).
 */
export function musicGainAt(c: MusicClip, tUs: number, layout: Layout | undefined): number {
  const total = layout?.totalUs ?? Infinity;
  const dur = Math.min(c.durationUs, total - c.startUs);
  const local = tUs - c.startUs;
  if (local < 0 || local >= dur) return 0;
  const fi = Math.min(c.fadeInUs, dur);
  const fo = Math.min(c.fadeOutUs, dur - fi);
  let g = c.volume;
  if (fi > 0 && local < fi) g *= local / fi;
  if (fo > 0 && local > dur - fo) g *= (dur - local) / fo;
  const lin = layout?.fadeIn.audioUs ?? 0;
  const lout = layout?.fadeOut.audioUs ?? 0;
  if (lin > 0 && tUs < lin) g *= tUs / lin;
  if (lout > 0 && tUs > total - lout) g *= Math.max(0, (total - tUs) / lout);
  return Math.max(0, g);
}
