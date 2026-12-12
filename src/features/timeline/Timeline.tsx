import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Magnet, MousePointer2, Scissors, Trash2, ZoomIn, ZoomOut, Maximize2, Type, Film, AudioLines } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { registerDrop } from "@/lib/dnd";
import { cn } from "@/lib/utils";
import { useEditor } from "@/stores/editor";
import { createFromPayload } from "@/features/overlays/create";
import { AUDIO_ROW_H, LABEL_W, OVERLAY_ROW_H, RULER_H, VIDEO_ROW_H, fmtRuler, tickStep } from "./geometry";
import { VideoTrack } from "./VideoTrack";
import { AudioTrack } from "./AudioTrack";
import { OverlayTracks } from "./OverlayTracks";
import { splitAtPlayhead, deleteSelection } from "./actions";

export interface Viewport { left: number; width: number }

// Zoom slider maps 0..100 to px/sec logarithmically.
const ZMIN = 0.05, ZMAX = 400;
const toSlider = (pps: number) => (Math.log(pps / ZMIN) / Math.log(ZMAX / ZMIN)) * 100;
const fromSlider = (v: number) => ZMIN * Math.pow(ZMAX / ZMIN, v / 100);

function Ruler({ pps, vp, totalUs }: { pps: number; vp: Viewport; totalUs: number }) {
  const inUs = useEditor((s) => s.inUs);
  const outUs = useEditor((s) => s.outUs);
  const step = tickStep(pps);
  const first = Math.max(0, Math.floor((vp.left - LABEL_W) / pps / step) * step);
  const last = (vp.left + vp.width) / pps;
  const ticks: number[] = [];
  for (let s = first; s <= last && ticks.length < 400; s += step) ticks.push(+s.toFixed(3));
  const scrub = (e: React.PointerEvent) => {
    const el = e.currentTarget as HTMLElement;
    const r = el.getBoundingClientRect();
    const st = useEditor.getState();
    st.setPlaying(false);
    const set = (cx: number) => st.setPlayhead(((cx - r.left) / pps) * 1e6);
    set(e.clientX);
    const move = (ev: PointerEvent) => set(ev.clientX);
    const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  return (
    <div className="relative h-full cursor-ew-resize border-b border-border bg-panel" style={{ width: (totalUs / 1e6) * pps + 400 }} onPointerDown={scrub}>
      {inUs !== null && outUs !== null && outUs > inUs && (
        <div className="absolute inset-y-0 bg-accent/15" style={{ left: (inUs / 1e6) * pps, width: ((outUs - inUs) / 1e6) * pps }} />
      )}
      {ticks.map((s) => (
        <div key={s} className="absolute bottom-0 top-0" style={{ left: s * pps }}>
          <div className="absolute bottom-0 h-2 w-px bg-border-strong" />
          <div className="absolute left-1 top-1 whitespace-nowrap font-mono text-[10px] text-faint">{fmtRuler(s, step)}</div>
          {[1, 2, 3, 4].map((k) => <div key={k} className="absolute bottom-0 h-1 w-px bg-border" style={{ left: (k * step * pps) / 5 }} />)}
        </div>
      ))}
    </div>
  );
}

function Playhead({ pps, height, scrollRef }: { pps: number; height: number; scrollRef: React.RefObject<HTMLDivElement | null> }) {
  const t = useEditor((s) => s.playheadUs);
  const playing = useEditor((s) => s.playing);
  const x = LABEL_W + (t / 1e6) * pps;
  // Follow the playhead during playback (page-style).
  useEffect(() => {
    const el = scrollRef.current;
    if (!el || !playing) return;
    if (x > el.scrollLeft + el.clientWidth - 40 || x < el.scrollLeft + LABEL_W) el.scrollLeft = x - LABEL_W - 40;
  }, [x, playing, scrollRef]);
  return (
    <div className="pointer-events-none absolute top-0 z-40" style={{ left: x, height }}>
      <div className="absolute -left-[5px] top-0 h-3 w-[11px] rounded-b-sm bg-accent" style={{ clipPath: "polygon(0 0,100% 0,100% 60%,50% 100%,0 60%)" }} />
      <div className="absolute left-0 top-0 h-full w-px bg-accent" />
    </div>
  );
}

export function Timeline() {
  const snap = useEditor((s) => s.snapshot);
  const pps = useEditor((s) => s.pxPerSec);
  const tool = useEditor((s) => s.tool);
  const snapping = useEditor((s) => s.snapping);
  const selection = useEditor((s) => s.selection);
  const { setTool, setSnapping, setZoom } = useEditor.getState();
  const scrollRef = useRef<HTMLDivElement>(null);
  const [vp, setVp] = useState<Viewport>({ left: 0, width: 1200 });
  const totalUs = snap?.layout.totalUs ?? 0;
  const overlayTracks = Math.min(6, Math.max(1, ...(snap?.timeline.overlays.map((o) => o.track + 2) ?? [1])));
  const contentH = RULER_H + overlayTracks * OVERLAY_ROW_H + VIDEO_ROW_H + AUDIO_ROW_H + 8;

  const measure = useCallback(() => {
    const el = scrollRef.current;
    if (el) setVp({ left: el.scrollLeft, width: el.clientWidth });
  }, []);
  useLayoutEffect(() => {
    measure();
    const el = scrollRef.current;
    if (!el) return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [measure]);

  const fit = () => {
    const el = scrollRef.current;
    if (!el || totalUs <= 0) return;
    setZoom((el.clientWidth - LABEL_W - 40) / (totalUs / 1e6));
    el.scrollLeft = 0;
  };

  // Zoom around the cursor with ⌘/Ctrl + wheel (and trackpad pinch).
  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      const st = useEditor.getState();
      const r = el.getBoundingClientRect();
      const cx = e.clientX - r.left;
      const sec = (el.scrollLeft + cx - LABEL_W) / st.pxPerSec;
      const next = Math.max(ZMIN, Math.min(ZMAX, st.pxPerSec * Math.exp(-e.deltaY * 0.01)));
      st.setZoom(next);
      requestAnimationFrame(() => { el.scrollLeft = sec * next + LABEL_W - cx; });
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  useEffect(() => registerDrop("timeline", (p, cx, _cy, el) => {
    const sc = scrollRef.current;
    if (!sc) return;
    const r = sc.getBoundingClientRect();
    const us = ((sc.scrollLeft + cx - r.left - LABEL_W) / useEditor.getState().pxPerSec) * 1e6;
    const track = el.dataset.track ? Number(el.dataset.track) : undefined;
    void createFromPayload(p, us, { track });
  }), []);

  const canDelete = selection?.type === "part" || selection?.type === "overlay";

  return (
    <div className="flex h-full flex-col bg-panel">
      <div className="flex h-9 shrink-0 items-center gap-1 border-b border-border px-2">
        <Tip content="Select tool" shortcut="V"><Button variant="ghost" size="icon-sm" className={cn(tool === "select" && "bg-raised text-fg")} onClick={() => setTool("select")}><MousePointer2 /></Button></Tip>
        <Tip content="Blade tool — click a part to split it" shortcut="B"><Button variant="ghost" size="icon-sm" className={cn(tool === "blade" && "bg-raised text-fg")} onClick={() => setTool("blade")}><Scissors /></Button></Tip>
        <div className="mx-1 h-4 w-px bg-border" />
        <Tip content="Split at playhead" shortcut="S"><Button variant="ghost" size="sm" disabled={!snap?.timeline.parts.length} onClick={() => void splitAtPlayhead()}><Scissors /> Split</Button></Tip>
        <Tip content="Delete selected (undoable)" shortcut="⌫"><Button variant="ghost" size="icon-sm" disabled={!canDelete} onClick={() => void deleteSelection()}><Trash2 /></Button></Tip>
        <Tip content="Snapping" shortcut="N"><Button variant="ghost" size="icon-sm" className={cn(snapping && "text-accent")} onClick={() => setSnapping(!snapping)}><Magnet /></Button></Tip>
        <div className="flex-1" />
        <div className="mr-3 hidden items-center gap-3 text-[10px] text-faint lg:flex">
          <span className="flex items-center gap-1"><span className="hatch-remove size-2.5 rounded-sm" />Safe trim</span>
          <span className="flex items-center gap-1"><span className="hatch-review size-2.5 rounded-sm" />Needs review</span>
          <span className="flex items-center gap-1"><span className="size-2 rotate-45 bg-transition" />Join</span>
        </div>
        <Tip content="Zoom out" shortcut="−"><Button variant="ghost" size="icon-sm" onClick={() => setZoom(pps / 1.5)}><ZoomOut /></Button></Tip>
        <Slider className="w-28" value={toSlider(pps)} min={0} max={100} step={0.5} onChange={(v) => setZoom(fromSlider(v))} />
        <Tip content="Zoom in" shortcut="+"><Button variant="ghost" size="icon-sm" onClick={() => setZoom(pps * 1.5)}><ZoomIn /></Button></Tip>
        <Tip content="Fit timeline" shortcut="\"><Button variant="ghost" size="icon-sm" onClick={fit}><Maximize2 /></Button></Tip>
      </div>

      <div ref={scrollRef} onScroll={measure} className={cn("relative min-h-0 flex-1 overflow-auto", tool === "blade" && "cursor-crosshair")}>
        <div className="relative" style={{ width: LABEL_W + (totalUs / 1e6) * pps + 400, minHeight: contentH }}>
          <div className="sticky top-0 z-30 flex" style={{ height: RULER_H }}>
            <div className="sticky left-0 z-10 shrink-0 border-b border-r border-border bg-panel" style={{ width: LABEL_W }} />
            <Ruler pps={pps} vp={vp} totalUs={totalUs} />
          </div>
          <OverlayTracks pps={pps} rows={overlayTracks} />
          <Row label="Video" icon={<Film className="size-3.5" />} height={VIDEO_ROW_H}><VideoTrack pps={pps} vp={vp} /></Row>
          <Row label="Audio" icon={<AudioLines className="size-3.5" />} height={AUDIO_ROW_H}><AudioTrack pps={pps} vp={vp} /></Row>
          <Playhead pps={pps} height={contentH} scrollRef={scrollRef} />
        </div>
      </div>
    </div>
  );
}

export function Row({ label, icon, height, children, drop, track }: { label: string; icon: React.ReactNode; height: number; children?: React.ReactNode; drop?: boolean; track?: number }) {
  return (
    <div className="flex border-b border-border/70" style={{ height }}>
      <div className="sticky left-0 z-20 flex shrink-0 items-center gap-1.5 border-r border-border bg-panel px-3 text-[11px] text-muted" style={{ width: LABEL_W }}>
        {icon}{label}
      </div>
      <div className="relative min-w-0 flex-1" data-drop={drop ? "timeline" : undefined} data-track={track}>{children}</div>
    </div>
  );
}

export const OverlayRowIcon = <Type className="size-3.5" />;
