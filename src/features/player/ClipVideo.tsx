import { useEffect, useRef } from "react";
import { api, fileSrc, isTauri } from "@/ipc/api";
import type { Overlay } from "@/ipc/types";
import { useEditor } from "@/stores/editor";
import { clipGainAt } from "@/features/overlays/clip";

const DRIFT_PLAYING_S = 0.25;
const DRIFT_PAUSED_S = 0.04;

/**
 * A video clip on a track, following the playhead and the preview speed; its
 * audio uses the export gain (clipGainAt ↔ compile.rs). The file is only read.
 */
export function ClipVideo({ o, master, style }: { o: Overlay; master: number; style: React.CSSProperties }) {
  const ref = useRef<HTMLVideoElement>(null);
  const path = o.clip?.path;

  useEffect(() => {
    const el = ref.current;
    if (!el || !path) return;
    const ready = isTauri() ? api.allowClip(path) : Promise.resolve();
    void ready.then(() => { el.src = fileSrc(path) ?? ""; }).catch(() => {});
    return () => { el.pause(); el.removeAttribute("src"); };
  }, [path]);

  useEffect(() => {
    const sync = (st: ReturnType<typeof useEditor.getState>) => {
      const el = ref.current;
      const c = o.clip;
      if (!el || !c) return;
      const t = st.playheadUs;
      const inside = t >= o.startUs && t < o.endUs;
      const gain = clipGainAt(o, t, st.snapshot?.layout) * master;
      el.muted = gain <= 0;
      el.volume = Math.min(1, gain);
      if (el.playbackRate !== st.previewRate) el.playbackRate = st.previewRate;
      if (el.readyState < 1) return;
      const target = (c.sourceInUs + Math.min(Math.max(0, t - o.startUs), o.endUs - o.startUs)) / 1e6;
      const drift = Math.abs(el.currentTime - target);
      if (st.playing && inside) {
        if (drift > DRIFT_PLAYING_S && !el.seeking) el.currentTime = target;
        if (el.paused) void el.play().catch(() => {});
      } else {
        if (!el.paused) el.pause();
        if (drift > DRIFT_PAUSED_S && !el.seeking) el.currentTime = target;
      }
    };
    sync(useEditor.getState());
    return useEditor.subscribe(sync);
  }, [o, master]);

  return <video ref={ref} muted playsInline preload="auto" className="pointer-events-none relative size-full" style={{ objectFit: "fill", ...style }}
    onLoadedMetadata={() => { const el = ref.current; if (el) el.currentTime = (o.clip?.sourceInUs ?? 0) / 1e6; }} />;
}
