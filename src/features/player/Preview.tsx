import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Loader2, X } from "lucide-react";
import { fileSrc } from "@/ipc/api";
import { registerDrop } from "@/lib/dnd";
import { cn } from "@/lib/utils";
import { useEditor, useFrameSize } from "@/stores/editor";
import { createFromPayload } from "@/features/overlays/create";
import { mixAt, upcoming } from "./mix";
import { readMain, stepClock } from "./clock";
import { MusicPlayer } from "./MusicPlayer";
import { OverlayLayer } from "./OverlayLayer";
import { Transport } from "./Transport";

/** Video elements: two for a crossfade plus one to preload the next part. */
const SLOTS = 3;
/** Start loading the next part this early so a cut never waits on a seek. */
const PRELOAD_US = 4_000_000;
const DRIFT_PLAYING_S = 0.25;
const DRIFT_PAUSED_S = 0.02;

/** Fits a w:h box into the container. */
function useFit(ref: React.RefObject<HTMLDivElement | null>, aspect: number) {
  const [box, setBox] = useState({ w: 0, h: 0 });
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(() => {
      const cw = el.clientWidth - 24, ch = el.clientHeight - 24;
      const w = Math.max(0, Math.min(cw, ch * aspect));
      setBox({ w, h: w / aspect });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, [ref, aspect]);
  return box;
}

function SourcePreview({ assetId }: { assetId: string }) {
  const asset = useEditor((s) => s.assets.find((a) => a.id === assetId));
  const close = useEditor((s) => s.setSourceMode);
  return (
    <div className="flex min-h-0 flex-1 flex-col bg-black">
      <div className="flex items-center gap-2 border-b border-border bg-panel px-3 py-1.5 text-xs">
        <span className="rounded bg-review/20 px-1.5 py-0.5 text-[10px] font-semibold text-review">SOURCE</span>
        <span className="truncate">{asset?.displayName} — original recording, untrimmed (read-only)</span>
        <span className="flex-1" />
        <button onClick={() => close(null)} className="rounded p-1 text-muted hover:bg-hover hover:text-fg" aria-label="Close source preview"><X className="size-3.5" /></button>
      </div>
      {asset?.previewPath ? <video className="min-h-0 flex-1" src={fileSrc(asset.previewPath)} controls autoPlay={false} /> : <div className="grid flex-1 place-items-center text-xs text-muted">Preview is being prepared…</div>}
    </div>
  );
}

export function Preview() {
  const sourceMode = useEditor((s) => s.sourceMode);
  if (sourceMode) return <SourcePreview assetId={sourceMode} />;
  return <ProgramPreview />;
}

function ProgramPreview() {
  const containerRef = useRef<HTMLDivElement>(null);
  const frameRef = useRef<HTMLDivElement>(null);
  const videos = useRef<(HTMLVideoElement | null)[]>([]);
  const slotPart = useRef<(number | null)[]>(Array(SLOTS).fill(null));
  const blackRef = useRef<HTMLDivElement>(null);
  const { w: fw, h: fh } = useFrameSize();
  const box = useFit(containerRef, fw / fh);
  const layout = useEditor((s) => s.snapshot?.layout);
  const assets = useEditor((s) => s.assets);
  const playing = useEditor((s) => s.playing);
  const playheadUs = useEditor((s) => s.playheadUs);
  const [volume, setVolume] = useState(1);
  const [waiting, setWaiting] = useState(false);
  const missingPreview = layout?.parts.some((p) => !assets.find((a) => a.id === p.assetId)?.previewPath) ?? false;

  /** Points every slot at the right part/time for output time t. */
  const apply = (t: number, isPlaying: boolean) => {
    if (!layout || layout.parts.length === 0) return;
    const mix = mixAt(layout, t);
    const wanted = mix.layers.map((l) => l.index);
    const pre = isPlaying ? upcoming(layout, t, PRELOAD_US) : null;
    const need = pre !== null && !wanted.includes(pre) ? [...wanted, pre] : wanted;
    // Keep slots already holding a needed part; give the rest to free slots.
    const assign = [...slotPart.current];
    for (let s = 0; s < SLOTS; s++) if (assign[s] !== null && !need.includes(assign[s]!)) assign[s] = null;
    for (const idx of need) {
      if (assign.includes(idx)) continue;
      const free = assign.findIndex((x) => x === null);
      if (free >= 0) assign[free] = idx;
    }
    slotPart.current = assign;
    let anyWaiting = false;
    for (let s = 0; s < SLOTS; s++) {
      const v = videos.current[s];
      const idx = assign[s];
      if (!v) continue;
      if (idx === null) {
        v.style.opacity = "0";
        if (!v.paused) v.pause();
        continue;
      }
      const part = layout.parts[idx];
      const asset = assets.find((a) => a.id === part.assetId);
      const src = fileSrc(asset?.previewPath);
      if (src && v.dataset.src !== src) {
        v.dataset.src = src;
        v.src = src;
      }
      const layer = mix.layers.find((l) => l.index === idx);
      const order = mix.layers.findIndex((l) => l.index === idx);
      const targetS = (layer ? layer.sourceUs : part.sourceInUs) / 1e6;
      v.style.opacity = layer ? String(layer.opacity) : "0";
      v.style.transform = layer && layer.scale !== 1 ? `scale(${layer.scale})` : "";
      v.style.filter = layer && layer.blur > 0 ? `blur(${(layer.blur * box.h).toFixed(1)}px)` : "";
      // Preview speed (1–2×) only changes how fast the preview plays, never the export.
      const rate = (layer?.rate ?? part.speed ?? 1) * useEditor.getState().previewRate;
      if (v.playbackRate !== rate) v.playbackRate = rate;
      v.style.zIndex = String(order < 0 ? 0 : order + 1);
      // Part gain above 100% is heard at 100% here; export applies the full gain.
      v.volume = layer ? Math.min(1, layer.volume * volume * (part.volume ?? 1)) : 0;
      v.muted = !layer;
      if (v.readyState < 1) { anyWaiting = anyWaiting || !!layer; continue; }
      const drift = Math.abs(v.currentTime - targetS);
      if (isPlaying && layer) {
        if (drift > DRIFT_PLAYING_S && !v.seeking) v.currentTime = targetS;
        if (v.paused) void v.play().catch(() => {});
        if (v.readyState < 3) anyWaiting = true;
      } else {
        if (!v.paused) v.pause();
        if (drift > DRIFT_PAUSED_S && !v.seeking) v.currentTime = targetS;
      }
    }
    if (blackRef.current) blackRef.current.style.opacity = String(mix.black);
    setWaiting(anyWaiting);
  };

  // Playback clock: follows the main visible video when it is running, else wall clock.
  useEffect(() => {
    if (!playing || !layout) return;
    let raf = 0;
    let last = performance.now();
    let clock = { t: useEditor.getState().playheadUs, stalledUs: 0 };
    if (clock.t >= layout.totalUs - 50_000) clock = { t: 0, stalledUs: 0 };
    const tick = (now: number) => {
      // Cap one tick (tab in background, debugger) so the playhead never jumps far.
      const dtWall = Math.min(100_000, (now - last) * 1000);
      last = now;
      const mix = mixAt(layout, clock.t);
      const main = mix.layers[mix.layers.length - 1];
      const slot = main ? slotPart.current.indexOf(main.index) : -1;
      const v = slot >= 0 ? videos.current[slot] : null;
      const p = main ? layout.parts[main.index] : null;
      clock = stepClock(clock, dtWall, useEditor.getState().previewRate, p ? readMain(v, p.outStartUs, p.sourceInUs, p.speed) : null);
      let t = clock.t;
      if (t >= layout.totalUs) {
        t = layout.totalUs - 1;
        clock = { t, stalledUs: 0 };
        useEditor.getState().setPlaying(false);
      }
      useEditor.getState().setPlayhead(t);
      apply(t, true);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    const els = videos.current;
    return () => {
      cancelAnimationFrame(raf);
      els.forEach((v) => v?.pause());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playing, layout, assets, volume]);

  // Scrubbing / paused updates.
  useEffect(() => {
    if (!playing) apply(playheadUs, false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playheadUs, playing, layout, assets]);

  // Drop overlays onto the frame.
  useEffect(() => registerDrop("preview", (p, cx, cy) => {
    const r = frameRef.current?.getBoundingClientRect();
    if (!r) return;
    void createFromPayload(p, useEditor.getState().playheadUs, { center: { x: (cx - r.left) / r.width, y: (cy - r.top) / r.height } });
  }), []);

  const empty = !layout || layout.parts.length === 0;

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-stage">
      <div ref={containerRef} className="relative grid min-h-0 flex-1 place-items-center overflow-hidden" data-drop="preview"
        onPointerDown={(e) => { if (e.target === e.currentTarget) useEditor.getState().setSelection(null); }}>
        <div ref={frameRef} className="relative overflow-hidden bg-black shadow-[0_0_0_1px_rgba(255,255,255,0.06)]" style={{ width: box.w, height: box.h }}>
          {Array.from({ length: SLOTS }).map((_, i) => (
            <video key={i} ref={(el) => { videos.current[i] = el; }} className="absolute inset-0 size-full object-contain" style={{ opacity: 0 }} playsInline preload="auto"
              onLoadedMetadata={() => apply(useEditor.getState().playheadUs, useEditor.getState().playing)}
              onSeeked={() => !useEditor.getState().playing && apply(useEditor.getState().playheadUs, false)} />
          ))}
          <div ref={blackRef} className="pointer-events-none absolute inset-0 z-10 bg-black" style={{ opacity: empty ? 1 : 0 }} />
          {!empty && <OverlayLayer frameW={fw} frameH={fh} boxW={box.w} boxH={box.h} master={volume} />}
          {!empty && <MusicPlayer master={volume} />}
          {empty && <div className="absolute inset-0 z-20 grid place-items-center text-xs text-muted">Import recorded parts to start</div>}
          {waiting && playing && <Loader2 className="absolute right-3 top-3 z-30 size-4 animate-spin text-white/70" />}
        </div>
        {missingPreview && !empty && (
          <div className={cn("absolute left-3 top-3 rounded bg-review/15 px-2 py-1 text-[11px] text-review")}>Preparing a preview copy of an MKV part… (original untouched)</div>
        )}
      </div>
      <Transport volume={volume} setVolume={setVolume} />
    </div>
  );
}
