import { useState } from "react";
import { filmTileStyle } from "@/components/FilmTile";
import type { Asset, PartLayout, Protection, Suggestion } from "@/ipc/types";
import { cn } from "@/lib/utils";
import { useEditor } from "@/stores/editor";
import type { Viewport } from "./Timeline";
import { LABEL_W, VIDEO_ROW_H, snapUs } from "./geometry";
import { splitAtOutput } from "./actions";
import { outputToSource, sourceToOutput } from "@/features/player/mix";
import { JOIN_LABEL } from "@/features/transitions/TransitionsPanel";

const MIN_RETAINED_US = 500_000;
const STRIP_H = VIDEO_ROW_H - 22;

interface TrimDraft { partId: string; inUs: number; outUs: number; snapped: number | null }

function Filmstrip({ asset, inUs, pps, left, width, vp }: { asset: Asset; inUs: number; pps: number; left: number; width: number; vp: Viewport }) {
  const fs = asset.filmstrip;
  if (!fs) return <div className="absolute inset-x-0 bottom-0 top-[18px] bg-[repeating-linear-gradient(90deg,#1c2330_0_2px,#161b24_2px_64px)]" />;
  const tileW = fs.tileW * (STRIP_H / fs.tileH);
  // Only the tiles inside the viewport.
  const visL = Math.max(0, vp.left - LABEL_W - left);
  const visR = Math.min(width, vp.left + vp.width - LABEL_W - left);
  const tiles: { x: number; idx: number }[] = [];
  for (let x = Math.floor(visL / tileW) * tileW; x < visR; x += tileW) {
    const srcUs = inUs + ((x + tileW / 2) / pps) * 1e6;
    tiles.push({ x, idx: Math.floor(srcUs / fs.intervalUs) });
  }
  return (
    <div className="absolute inset-x-0 bottom-0 overflow-hidden" style={{ top: 18 }}>
      {tiles.map((t) => <div key={t.x} className="absolute top-0 opacity-90" style={{ ...filmTileStyle(fs, t.idx, STRIP_H), left: t.x }} />)}
    </div>
  );
}

function SuggestionZones({ sugg, inUs, outUs, pps }: { sugg: Suggestion[]; inUs: number; outUs: number; pps: number }) {
  const setLeftTab = useEditor((s) => s.setLeftTab);
  return (
    <>
      {sugg.map((s) => {
        const a = Math.max(s.startUs, inUs), b = Math.min(s.endUs, outUs);
        if (b - a < 20_000) return null;
        return (
          <div key={s.id} title={`${s.kind === "trim_start" ? "Silent start" : s.kind === "trim_end" ? "Silent end" : "Silent pause"} ${((s.endUs - s.startUs) / 1e6).toFixed(1)}s — ${s.needsReview ? "needs review" : "safe to trim"}`}
            onPointerDown={(e) => { e.stopPropagation(); setLeftTab("review"); }}
            className={cn("absolute bottom-0 top-[18px] z-[2] cursor-pointer border-x border-white/20", s.needsReview ? "hatch-review" : "hatch-remove")}
            style={{ left: ((a - inUs) / 1e6) * pps, width: Math.max(2, ((b - a) / 1e6) * pps) }} />
        );
      })}
    </>
  );
}

/** Protected source ranges: a green band along the top of the filmstrip. */
function ProtectionBands({ prots, inUs, outUs, pps }: { prots: Protection[]; inUs: number; outUs: number; pps: number }) {
  return (
    <>
      {prots.map((p) => {
        const a = Math.max(p.startUs, inUs), b = Math.min(p.endUs, outUs);
        if (b <= a) return null;
        return <div key={p.id} title={`Protected: ${p.reason}`} className="pointer-events-none absolute top-[18px] z-[3] h-1.5 bg-keep"
          style={{ left: ((a - inUs) / 1e6) * pps, width: Math.max(2, ((b - a) / 1e6) * pps) }} />;
      })}
    </>
  );
}

export function VideoTrack({ pps, vp }: { pps: number; vp: Viewport }) {
  const snap = useEditor((s) => s.snapshot);
  const assets = useEditor((s) => s.assets);
  const suggestions = useEditor((s) => s.suggestions);
  const protections = useEditor((s) => s.protections);
  const selection = useEditor((s) => s.selection);
  const tool = useEditor((s) => s.tool);
  const [draft, setDraft] = useState<TrimDraft | null>(null);
  if (!snap) return null;
  const l = snap.layout;
  const x = (us: number) => (us / 1e6) * pps;

  const startTrim = (e: React.PointerEvent, p: PartLayout, side: "in" | "out") => {
    e.stopPropagation();
    e.preventDefault();
    const st = useEditor.getState();
    st.setSelection({ type: "part", id: p.partId });
    const part = snap.timeline.parts.find((q) => q.id === p.partId);
    const asset = assets.find((a) => a.id === p.assetId);
    if (!part) return;
    const sx = e.clientX;
    const speech = asset?.analysis;
    const targets = [speech?.speechStartUs, speech?.speechEndUs, 0, part.assetDurationUs].filter((v): v is number => typeof v === "number");
    // Also snap to the playhead (converted into this part's source time).
    targets.push(outputToSource(p, st.playheadUs));
    let cur: TrimDraft = { partId: p.partId, inUs: part.sourceInUs, outUs: part.sourceOutUs, snapped: null };
    const move = (ev: PointerEvent) => {
      const d = ((ev.clientX - sx) / pps) * 1e6 * (p.speed || 1);
      if (side === "in") {
        const raw = Math.min(Math.max(0, part.sourceInUs + d), part.sourceOutUs - MIN_RETAINED_US);
        const s = snapUs(raw, targets, pps, st.snapping);
        cur = { ...cur, inUs: Math.round(Math.min(Math.max(0, s.us), part.sourceOutUs - MIN_RETAINED_US)), snapped: s.snapped };
      } else {
        const raw = Math.max(Math.min(part.assetDurationUs, part.sourceOutUs + d), part.sourceInUs + MIN_RETAINED_US);
        const s = snapUs(raw, targets, pps, st.snapping);
        cur = { ...cur, outUs: Math.round(Math.max(Math.min(part.assetDurationUs, s.us), part.sourceInUs + MIN_RETAINED_US)), snapped: s.snapped };
      }
      setDraft(cur);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      if (cur.inUs !== part.sourceInUs || cur.outUs !== part.sourceOutUs) {
        void st.edit({ type: "setTrim", partId: part.id, sourceInUs: cur.inUs, sourceOutUs: cur.outUs }).finally(() => setDraft(null));
      } else setDraft(null);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const fadeDrag = (e: React.PointerEvent, which: "in" | "out") => {
    e.stopPropagation();
    e.preventDefault();
    const st = useEditor.getState();
    const t = snap.timeline;
    const sx = e.clientX;
    const base = which === "in" ? t.fadeInUs : t.fadeOutUs;
    let cur = base;
    const el = e.currentTarget as HTMLElement;
    const move = (ev: PointerEvent) => {
      const d = ((ev.clientX - sx) / pps) * 1e6 * (which === "in" ? 1 : -1);
      cur = Math.round(Math.min(5_000_000, Math.max(0, base + d)) / 50_000) * 50_000;
      el.dataset.v = String(cur);
      el.title = `${(cur / 1e6).toFixed(2)}s`;
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      if (cur !== base) void st.edit({ type: "setFades", fadeInUs: which === "in" ? cur : t.fadeInUs, fadeOutUs: which === "out" ? cur : t.fadeOutUs });
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  return (
    <div className="absolute inset-0 py-1">
      {l.parts.map((p, i) => {
        const asset = assets.find((a) => a.id === p.assetId);
        const d = draft?.partId === p.partId ? draft : null;
        const inUs = d ? d.inUs : p.sourceInUs;
        const outUs = d ? d.outUs : p.sourceOutUs;
        const speed = p.speed || 1;
        const spps = pps / speed; // pixels per source second
        const left = x(sourceToOutput(p, inUs));
        const width = Math.max(4, x((outUs - inUs) / speed));
        const selected = selection?.type === "part" && selection.id === p.partId;
        const sugg = suggestions.filter((s) => s.assetId === p.assetId && s.status === "pending");
        const trimmedIn = inUs > 20_000, trimmedOut = asset ? asset.durationUs - outUs > 20_000 : false;
        return (
          <div key={p.partId}
            className={cn("group absolute bottom-1 top-1 overflow-hidden rounded-md border bg-[#1a2433]", selected ? "border-accent ring-1 ring-accent/60" : "border-[#2c3a52] hover:border-[#3f5272]", asset?.missing && "border-remove")}
            style={{ left, width, zIndex: selected ? 3 : 1 }}
            onPointerDown={(e) => {
              const st = useEditor.getState();
              if (tool === "blade") {
                const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
                void splitAtOutput(p.outStartUs + ((e.clientX - r.left) / pps) * 1e6);
                return;
              }
              st.setSelection({ type: "part", id: p.partId });
            }}>
            <div className="absolute inset-x-0 top-0 z-[3] flex h-[18px] items-center gap-1.5 bg-[#22304a] px-1.5 text-[10px]">
              <span className="font-semibold text-accent">{i + 1}</span>
              <span className="truncate text-fg/90">{asset?.displayName ?? "Missing"}</span>
              {speed !== 1 && <span className="shrink-0 rounded bg-amber-400/90 px-1 font-semibold text-black" title={`Plays ${speed}× faster (silent gap)`}>{speed}×</span>}
              <span className="ml-auto shrink-0 text-faint tabular-nums">{((outUs - inUs) / speed / 1e6).toFixed(1)}s</span>
            </div>
            {asset && <Filmstrip asset={asset} inUs={inUs} pps={spps} left={left} width={width} vp={vp} />}
            <SuggestionZones sugg={sugg} inUs={inUs} outUs={outUs} pps={spps} />
            <ProtectionBands prots={protections.filter((q) => q.assetId === p.assetId)} inUs={inUs} outUs={outUs} pps={spps} />
            {trimmedIn && <div className="absolute bottom-0 left-0 top-[18px] z-[2] w-1 bg-keep/70" title="Start trimmed" />}
            {trimmedOut && <div className="absolute bottom-0 right-0 top-[18px] z-[2] w-1 bg-keep/70" title="End trimmed" />}
            {tool === "select" && <>
              <div onPointerDown={(e) => startTrim(e, p, "in")} className="absolute inset-y-0 left-0 z-[4] w-2 cursor-ew-resize bg-transparent hover:bg-accent/70" title="Drag to trim the start" />
              <div onPointerDown={(e) => startTrim(e, p, "out")} className="absolute inset-y-0 right-0 z-[4] w-2 cursor-ew-resize bg-transparent hover:bg-accent/70" title="Drag to trim the end" />
            </>}
            {d && <div className="absolute left-1/2 top-5 z-[5] -translate-x-1/2 rounded bg-black/80 px-1.5 py-0.5 text-[10px] tabular-nums text-white">
              {draft?.snapped !== null ? "⦿ " : ""}in {(inUs / 1e6).toFixed(2)}s · out {(outUs / 1e6).toFixed(2)}s
            </div>}
          </div>
        );
      })}

      {l.joins.map((j, i) => {
        const selected = selection?.type === "join" && selection.index === i;
        const sel = () => useEditor.getState().setSelection({ type: "join", index: i });
        if (j.effectiveUs <= 0) {
          return (
            <button key={i} onPointerDown={(e) => { e.stopPropagation(); sel(); }} title={j.kind === "cut" ? "Cut" : "Transition too short here — cut"}
              className={cn("absolute top-1/2 z-[6] size-3.5 -translate-x-1/2 -translate-y-1/2 rotate-45 border border-black/40", selected ? "bg-white" : "bg-transition")}
              style={{ left: x(j.outStartUs) }} />
          );
        }
        return (
          <button key={i} onPointerDown={(e) => { e.stopPropagation(); sel(); }}
            title={`${JOIN_LABEL[j.kind]} ${(j.effectiveUs / 1e6).toFixed(2)}s${j.clamped ? " (shortened to protect speech)" : ""}`}
            className={cn("absolute bottom-1 top-[22px] z-[6] rounded-sm border", selected ? "border-white" : "border-transition/80", j.clamped && "border-dashed")}
            style={{ left: x(j.outStartUs), width: Math.max(8, x(j.effectiveUs)), background: j.kind === "dip" ? "linear-gradient(90deg,rgba(168,124,255,.5),rgba(0,0,0,.85),rgba(168,124,255,.5))" : "linear-gradient(135deg,rgba(168,124,255,.15),rgba(168,124,255,.55))" }}>
            <span className="absolute left-1/2 top-1/2 size-2.5 -translate-x-1/2 -translate-y-1/2 rotate-45 bg-transition" />
          </button>
        );
      })}

      {l.parts.length > 0 && <>
        <div className="pointer-events-none absolute bottom-1 top-[22px] z-[5] bg-gradient-to-r from-black/80 to-transparent" style={{ left: 0, width: x(l.fadeIn.videoUs) }} />
        <div onPointerDown={(e) => fadeDrag(e, "in")} title={`Fade in ${(l.fadeIn.videoUs / 1e6).toFixed(2)}s — drag`}
          className="absolute top-[18px] z-[7] size-3 -translate-x-1/2 cursor-ew-resize rounded-full border-2 border-white bg-panel shadow" style={{ left: Math.max(6, x(l.fadeIn.videoUs)) }} />
        <div className="pointer-events-none absolute bottom-1 top-[22px] z-[5] bg-gradient-to-l from-black/80 to-transparent" style={{ left: x(l.totalUs - l.fadeOut.videoUs), width: x(l.fadeOut.videoUs) }} />
        <div onPointerDown={(e) => fadeDrag(e, "out")} title={`Fade out ${(l.fadeOut.videoUs / 1e6).toFixed(2)}s — drag`}
          className="absolute top-[18px] z-[7] size-3 -translate-x-1/2 cursor-ew-resize rounded-full border-2 border-white bg-panel shadow" style={{ left: x(l.totalUs - l.fadeOut.videoUs) - (l.fadeOut.videoUs === 0 ? 6 : 0) }} />
      </>}
    </div>
  );
}
