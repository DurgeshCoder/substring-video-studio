import { useEffect, useRef } from "react";
import { api, fileSrc, isTauri } from "@/ipc/api";
import type { MusicClip } from "@/ipc/types";
import { useEditor } from "@/stores/editor";
import { musicGainAt } from "@/features/music/music";

const DRIFT_PLAYING_S = 0.25;
const DRIFT_PAUSED_S = 0.08;

/**
 * Plays the audio clips on all tracks in the preview, following the playhead, the preview
 * speed and the same gain curve as the export (musicGainAt ↔ compile.rs).
 */
export function MusicPlayer({ master }: { master: number }) {
  const music = useEditor((s) => s.snapshot?.timeline.music);
  const layout = useEditor((s) => s.snapshot?.layout);
  const tracks = useEditor((s) => s.snapshot?.timeline.tracks);
  const els = useRef(new Map<string, HTMLAudioElement>());

  // One <audio> per clip; the file is only read.
  useEffect(() => {
    const map = els.current;
    const ids = new Set((music ?? []).map((m) => m.id));
    for (const [id, el] of map) if (!ids.has(id)) { el.pause(); el.removeAttribute("src"); map.delete(id); }
    for (const m of music ?? []) {
      if (map.has(m.id)) continue;
      const el = new Audio();
      el.preload = "auto";
      map.set(m.id, el);
      const ready = isTauri() ? api.allowMusic(m.path) : Promise.resolve();
      void ready.then(() => { el.src = fileSrc(m.path) ?? ""; }).catch(() => {});
    }
  }, [music]);

  useEffect(() => () => { for (const el of els.current.values()) el.pause(); }, []);

  useEffect(() => {
    const clips: MusicClip[] = music ?? [];
    const sync = (st: ReturnType<typeof useEditor.getState>) => {
      const t = st.playheadUs;
      for (const c of clips) {
        const el = els.current.get(c.id);
        if (!el) continue;
        const total = layout?.totalUs ?? Infinity;
        const local = t - c.startUs;
        // Hidden tracks are silent here and left out of the export.
        const inside = local >= 0 && local < Math.min(c.durationUs, total - c.startUs) && !tracks?.[c.track]?.hidden;
        el.volume = inside ? Math.min(1, musicGainAt(c, t, layout) * master) : 0;
        if (el.playbackRate !== st.previewRate) el.playbackRate = st.previewRate;
        if (!inside || el.readyState < 1) { if (!el.paused) el.pause(); continue; }
        const target = (c.sourceInUs + local) / 1e6;
        const drift = Math.abs(el.currentTime - target);
        if (st.playing) {
          if (drift > DRIFT_PLAYING_S && !el.seeking) el.currentTime = target;
          if (el.paused) void el.play().catch(() => {});
        } else {
          if (!el.paused) el.pause();
          if (drift > DRIFT_PAUSED_S && !el.seeking) el.currentTime = target;
        }
      }
    };
    sync(useEditor.getState());
    return useEditor.subscribe(sync);
  }, [music, layout, master, tracks]);

  return null;
}
