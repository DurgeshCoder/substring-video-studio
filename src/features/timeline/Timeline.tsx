import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Magnet, MousePointer2, Plus, Scissors, Trash2, ZoomIn, ZoomOut, Maximize2, Type, Film, AudioLines } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { registerDrop } from "@/lib/dnd";
import { cn, timecode } from "@/lib/utils";
import { useEditor, useFps } from "@/stores/editor";
import { createFromPayload } from "@/features/overlays/create";
import { AUDIO_ROW_H, LABEL_W, OVERLAY_ROW_H, RULER_H, VIDEO_ROW_H, fmtRuler, tickStep } from "./geometry";
import { VideoTrack } from "./VideoTrack";
import { AudioTrack } from "./AudioTrack";
import { OverlayTracks } from "./OverlayTracks";
import { splitAtPlayhead, deleteSelection } from "./actions";
import { TimelineContextMenu } from "./ContextMenu";
import { MAX_TRACKS, addTrack, isLocked, trackCount } from "./tracks";
import { toast } from "sonner";

const ADD_ROW_H = 22;

/** Slim row above the overlay tracks: add a track. */
function AddTrackRow({ count }: { count: number }) {
  return (
    <div className="flex border-b border-border/70" style={{ height: ADD_ROW_H }}>
      <div className="sticky left-0 z-20 flex shrink-0 items-center border-r border-border bg-panel px-1.5" style={{ width: LABEL_W }}>
        <Tip content={count >= MAX_TRACKS ? `At most ${MAX_TRACKS} tracks` : "Add a track (text, images, video clips, audio)"}>
          <button onClick={() => void addTrack()} disabled={count >= MAX_TRACKS}
            className="flex h-[18px] items-center gap-1 rounded px-1.5 text-[10px] font-medium text-muted hover:bg-hover hover:text-fg disabled:opacity-40">
            <Plus className="size-3" /> Add track
          </button>
        </Tip>
      </div>
      <div className="flex-1" />
    </div>
  );
}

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
      {inUs !== null && <div className="absolute bottom-0 top-0 z-[1] w-[3px] rounded-l-sm bg-keep" style={{ left: (inUs / 1e6) * pps - 3 }} title="In point (I)" />}
      {outUs !== null && <div className="absolute bottom-0 top-0 z-[1] w-[3px] rounded-r-sm bg-remove" style={{ left: (outUs / 1e6) * pps }} title="Out point (O)" />}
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
  const fps = useFps();
  const x = LABEL_W + (t / 1e6) * pps;
  // Drag the playhead head to scrub (Camtasia-style).
  const drag = (e: React.PointerEvent) => {
    e.preventDefault();
    e.stopPropagation();
    const st = useEditor.getState();
    st.setPlaying(false);
    const x0 = e.clientX, t0 = st.playheadUs;
    const move = (ev: PointerEvent) => st.setPlayhead(t0 + ((ev.clientX - x0) / st.pxPerSec) * 1e6);
    const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  // Follow the playhead during playback (page-style).
  useEffect(() => {
    const el = scrollRef.current;
    if (!el || !playing) return;
    if (x > el.scrollLeft + el.clientWidth - 40 || x < el.scrollLeft + LABEL_W) el.scrollLeft = x - LABEL_W - 40;
  }, [x, playing, scrollRef]);
  return (
    <div className="pointer-events-none absolute top-0 z-40" style={{ left: x, height }}>
      <div onPointerDown={drag} title="Drag to scrub"
        className="pointer-events-auto absolute top-[3px] -translate-x-1/2 cursor-ew-resize whitespace-nowrap rounded bg-accent px-1.5 py-px font-mono text-[10px] font-medium leading-4 text-white shadow-md tabular-nums">
        {timecode(t, fps)}
      </div>
      <div className="absolute left-0 top-[22px] h-[calc(100%-22px)] w-px bg-accent shadow-[0_0_6px_rgba(91,140,255,.6)]" />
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
  const overlayTracks = trackCount(snap?.timeline);
  const contentH = RULER_H + ADD_ROW_H + overlayTracks * OVERLAY_ROW_H + VIDEO_ROW_H + AUDIO_ROW_H + 8;

  const measure = useCallback(() => {
    const el = scrollRef.current;
    if (el) {
      setVp({ left: el.scrollLeft, width: el.clientWidth });
      useEditor.getState().setTimelineViewW(el.clientWidth - LABEL_W);
    }
  }, []);

  // Scroll requests from zoom-to-fit / zoom-to-selection (after the new zoom is applied).
  useEffect(() => {
    const onScrollTo = (e: Event) => {
      const us = (e as CustomEvent<number>).detail;
      requestAnimationFrame(() => {
        const el = scrollRef.current;
        if (el) el.scrollLeft = Math.max(0, (us / 1e6) * useEditor.getState().pxPerSec - 40);
      });
    };
    window.addEventListener("lcwd:scroll-to", onScrollTo);
    return () => window.removeEventListener("lcwd:scroll-to", onScrollTo);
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
    if (totalUs > 0) useEditor.getState().zoomToRange(0, totalUs);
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
    if (track !== undefined && isLocked(useEditor.getState().snapshot?.timeline, track)) {
      toast.warning("That track is locked. Unlock it to add overlays.");
      return;
    }
    void createFromPayload(p, us, { track });
  }), []);

  const canDelete = selection?.type === "part" || selection?.type === "overlay" || selection?.type === "music";

  return (
    <div className="flex h-full flex-col bg-panel">
      <div className="flex h-9 shrink-0 items-center gap-1 border-b border-border px-2">
        <Tip content="Select tool" k="selectTool"><Button variant="ghost" size="icon-sm" className={cn(tool === "select" && "bg-raised text-fg")} onClick={() => setTool("select")}><MousePointer2 /></Button></Tip>
        <Tip content="Blade tool — click a part to split it" k="bladeTool"><Button variant="ghost" size="icon-sm" className={cn(tool === "blade" && "bg-raised text-fg")} onClick={() => setTool("blade")}><Scissors /></Button></Tip>
        <div className="mx-1 h-4 w-px bg-border" />
        <Tip content="Split at playhead" k="split"><Button variant="ghost" size="sm" disabled={!snap?.timeline.parts.length} onClick={() => void splitAtPlayhead()}><Scissors /> Split</Button></Tip>
        <Tip content="Delete selected (undoable)" k="delete"><Button variant="ghost" size="icon-sm" disabled={!canDelete} onClick={() => void deleteSelection()}><Trash2 /></Button></Tip>
        <Tip content="Snapping" k="snapping"><Button variant="ghost" size="icon-sm" className={cn(snapping && "text-accent")} onClick={() => setSnapping(!snapping)}><Magnet /></Button></Tip>
        <div className="flex-1" />
        <TimeReadout />
        <div className="flex-1" />
        <div className="mr-3 hidden items-center gap-3 text-[10px] text-faint xl:flex">
          <span className="flex items-center gap-1"><span className="hatch-remove size-2.5 rounded-sm" />Safe trim</span>
          <span className="flex items-center gap-1"><span className="hatch-review size-2.5 rounded-sm" />Needs review</span>
          <span className="flex items-center gap-1"><span className="size-2 rotate-45 bg-transition" />Join</span>
        </div>
        <Tip content="Zoom out" k="zoomOut"><Button variant="ghost" size="icon-sm" onClick={() => setZoom(pps / 1.5)}><ZoomOut /></Button></Tip>
        <Slider className="w-28" value={toSlider(pps)} min={0} max={100} step={0.5} onChange={(v) => setZoom(fromSlider(v))} />
        <Tip content="Zoom in" k="zoomIn"><Button variant="ghost" size="icon-sm" onClick={() => setZoom(pps * 1.5)}><ZoomIn /></Button></Tip>
        <Tip content="Zoom to fit" k="zoomFit"><Button variant="ghost" size="icon-sm" onClick={fit}><Maximize2 /></Button></Tip>
      </div>

      <div ref={scrollRef} onScroll={measure} className={cn("relative min-h-0 flex-1 overflow-auto", tool === "blade" && "cursor-crosshair")}>
        <div className="relative" style={{ width: LABEL_W + (totalUs / 1e6) * pps + 400, minHeight: contentH }}>
          <div className="sticky top-0 z-30 flex" style={{ height: RULER_H }}>
            <div className="sticky left-0 z-10 shrink-0 border-b border-r border-border bg-panel" style={{ width: LABEL_W }} />
            <Ruler pps={pps} vp={vp} totalUs={totalUs} />
          </div>
          <AddTrackRow count={overlayTracks} />
          <OverlayTracks pps={pps} rows={overlayTracks} />
          <Row label="Video" icon={<Film className="size-3.5" />} height={VIDEO_ROW_H}><VideoTrack pps={pps} vp={vp} /></Row>
          <Row label="Audio" icon={<AudioLines className="size-3.5" />} height={AUDIO_ROW_H}><AudioTrack pps={pps} vp={vp} /></Row>
          <Playhead pps={pps} height={contentH} scrollRef={scrollRef} />
          <TimelineContextMenu />
        </div>
      </div>
    </div>
  );
}

/** Playhead time / total, plus the in–out selection length when set (Camtasia-style readout). */
function TimeReadout() {
  const t = useEditor((s) => s.playheadUs);
  const total = useEditor((s) => s.snapshot?.layout.totalUs ?? 0);
  const inUs = useEditor((s) => s.inUs);
  const outUs = useEditor((s) => s.outUs);
  const fps = useFps();
  const sel = inUs !== null && outUs !== null && outUs > inUs ? outUs - inUs : null;
  return (
    <div className="flex items-center gap-2 font-mono text-[11px] tabular-nums">
      <span className="rounded bg-bg px-1.5 py-0.5 text-fg">{timecode(t, fps)}</span>
      <span className="text-faint">/ {timecode(total, fps)}</span>
      {sel !== null && <Tip content="Selection length (I → O)"><span className="rounded bg-accent/15 px-1.5 py-0.5 text-accent">sel {timecode(sel, fps)}</span></Tip>}
    </div>
  );
}

export function Row({ label, icon, height, children, drop, track, header, dim }: { label: string; icon: React.ReactNode; height: number; children?: React.ReactNode; drop?: boolean; track?: number; header?: React.ReactNode; dim?: boolean }) {
  return (
    <div className={cn("flex border-b border-border/70", dim && "[&>div:last-child]:opacity-40")} style={{ height }}>
      <div className="group/row sticky left-0 z-20 flex shrink-0 items-center gap-1.5 border-r border-border bg-panel px-3 text-[11px] text-muted" style={{ width: LABEL_W }}>
        {header ?? <>{icon}{label}</>}
      </div>
      <div className="relative min-w-0 flex-1" data-drop={drop ? "timeline" : undefined} data-track={track}>{children}</div>
    </div>
  );
}

export const OverlayRowIcon = <Type className="size-3.5" />;
