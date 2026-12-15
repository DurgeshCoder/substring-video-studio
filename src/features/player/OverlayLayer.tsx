import { useState } from "react";
import { fileSrc } from "@/ipc/api";
import type { Overlay } from "@/ipc/types";
import { BLUR_SIGMA_1080, overlayFrame } from "@/lib/anim";
import { clamp, cn } from "@/lib/utils";
import { useEditor } from "@/stores/editor";
import { updateOverlay } from "@/features/overlays/commit";
import { ClipVideo } from "./ClipVideo";

type Handle = "move" | "nw" | "ne" | "sw" | "se" | "e" | "w";
interface Draft { id: string; x: number; y: number; w: number; h: number }
const SNAP = 0.012;

function snap(v: number, targets: number[]) {
  for (const t of targets) if (Math.abs(v - t) < SNAP) return { v: t, hit: t };
  return { v, hit: null as number | null };
}

/** Renders overlay rasters over the preview, with move/resize for the selected one. */
export function OverlayLayer({ frameW, frameH, boxW, boxH, master }: { frameW: number; frameH: number; boxW: number; boxH: number; master: number }) {
  const allOverlays = useEditor((s) => s.snapshot?.timeline.overlays);
  const tracks = useEditor((s) => s.snapshot?.timeline.tracks);
  // Hidden tracks are not shown (or exported); locked ones cannot be moved here.
  const overlays = (allOverlays ?? []).filter((o) => !tracks?.[o.track]?.hidden);
  const locked = (o: Overlay) => !!tracks?.[o.track]?.locked;
  const t = useEditor((s) => s.playheadUs);
  const selection = useEditor((s) => s.selection);
  const drafts = useEditor((s) => s.draftRasters);
  const setSelection = useEditor((s) => s.setSelection);
  const [drag, setDrag] = useState<Draft | null>(null);
  const [guides, setGuides] = useState<{ x: number | null; y: number | null }>({ x: null, y: null });
  const selId = selection?.type === "overlay" ? selection.id : null;
  const scale = boxW / frameW;

  const start = (e: React.PointerEvent, o: Overlay, h: Handle) => {
    e.stopPropagation();
    e.preventDefault();
    setSelection({ type: "overlay", id: o.id });
    if (useEditor.getState().playing || locked(o)) return;
    const sx = e.clientX, sy = e.clientY;
    const base = { x: o.x, y: o.y, w: o.w, h: o.h };
    const aspect = o.w / o.h;
    let cur: Draft = { id: o.id, ...base };
    const move = (ev: PointerEvent) => {
      const dx = (ev.clientX - sx) / boxW, dy = (ev.clientY - sy) / boxH;
      let { x, y, w, h: hh } = base;
      if (h === "move") {
        const sx2 = snap(x + dx + w / 2, [0.5]);
        const sy2 = snap(y + dy + hh / 2, [0.5]);
        x = clamp(sx2.v - w / 2, -w * 0.5, 1 - w * 0.5);
        y = clamp(sy2.v - hh / 2, -hh * 0.5, 1 - hh * 0.5);
        setGuides({ x: sx2.hit, y: sy2.hit });
      } else {
        if (h.includes("e")) w = clamp(base.w + dx, 0.03, 1.5);
        if (h.includes("w")) { w = clamp(base.w - dx, 0.03, 1.5); x = base.x + base.w - w; }
        if (h.length === 2) {
          // Corner: keep aspect (images look wrong stretched; text keeps its layout).
          hh = w / aspect;
          if (h.includes("n")) y = base.y + base.h - hh;
        }
      }
      cur = { id: o.id, x, y, w, h: hh };
      setDrag(cur);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setGuides({ x: null, y: null });
      const changed = cur.x !== base.x || cur.y !== base.y || cur.w !== base.w || cur.h !== base.h;
      if (changed) void updateOverlay({ ...o, x: cur.x, y: cur.y, w: cur.w, h: cur.h }).finally(() => setDrag(null));
      else setDrag(null);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  return (
    <div className="absolute inset-0 z-20">
      {[...overlays].sort((a, b) => a.track - b.track).map((o) => {
        const f = overlayFrame(o, t, frameW, frameH);
        const selected = o.id === selId;
        const d = drag?.id === o.id ? drag : o;
        const video = o.kind === "video";
        const src = video ? null : drafts[o.id] ?? fileSrc(o.rasterPath);
        // A clip stays mounted around its time so it is loaded and on the right frame when it appears.
        const near = video && t > o.startUs - 3_000_000 && t < o.endUs + 1_000_000;
        if (!f.visible && !selected && !near) return null;
        return (
          <div key={o.id} className={cn("absolute", selected ? "cursor-move" : "cursor-pointer")}
            style={{ left: d.x * boxW + f.dx * scale, top: d.y * boxH + f.dy * scale, width: d.w * boxW, height: d.h * boxH, zIndex: 10 + o.track, pointerEvents: f.visible || selected ? undefined : "none" }}
            onPointerDown={(e) => start(e, o, "move")}>
            {src && f.blurAlpha > 0 && <img src={src} alt="" draggable={false} className="pointer-events-none absolute inset-0 size-full"
              style={{ opacity: f.blurAlpha, objectFit: "fill", transform: f.scale !== 1 ? `scale(${f.scale})` : undefined, filter: `blur(${((BLUR_SIGMA_1080 * boxH) / 1080).toFixed(1)}px)` }} />}
            {src && <img src={src} alt="" draggable={false} className="pointer-events-none relative size-full"
              style={{ opacity: f.visible ? f.alpha : 0.25, objectFit: "fill", transform: f.scale !== 1 ? `scale(${f.scale})` : undefined }} />}
            {video && <ClipVideo o={o} master={master} style={{
              opacity: f.visible ? f.alpha * (1 - f.blurAlpha * 0.5) : selected ? 0.25 : 0,
              transform: f.scale !== 1 ? `scale(${f.scale})` : undefined,
              // Blur animations on clips: CSS blur approximating the export's blurred copy.
              filter: f.blurAlpha > 0 ? `blur(${((BLUR_SIGMA_1080 * boxH * f.blurAlpha) / 1080).toFixed(1)}px)` : undefined }} />}
            {selected && (
              <div className="pointer-events-none absolute inset-0 outline outline-1 outline-overlay">
                {(["nw", "ne", "sw", "se", "e", "w"] as Handle[]).map((h) => (
                  <span key={h} onPointerDown={(e) => start(e, o, h)}
                    className={cn("pointer-events-auto absolute size-2.5 rounded-[2px] border border-overlay bg-white",
                      h === "nw" && "-left-1.5 -top-1.5 cursor-nwse-resize", h === "ne" && "-right-1.5 -top-1.5 cursor-nesw-resize",
                      h === "sw" && "-bottom-1.5 -left-1.5 cursor-nesw-resize", h === "se" && "-bottom-1.5 -right-1.5 cursor-nwse-resize",
                      h === "e" && "-right-1.5 top-1/2 -translate-y-1/2 cursor-ew-resize", h === "w" && "-left-1.5 top-1/2 -translate-y-1/2 cursor-ew-resize")} />
                ))}
                {!f.visible && <span className="absolute -top-5 left-0 whitespace-nowrap rounded bg-overlay/80 px-1 text-[10px] text-white">not visible at playhead</span>}
              </div>
            )}
          </div>
        );
      })}
      {guides.x !== null && <div className="pointer-events-none absolute inset-y-0 w-px bg-overlay" style={{ left: guides.x * boxW }} />}
      {guides.y !== null && <div className="pointer-events-none absolute inset-x-0 h-px bg-overlay" style={{ top: guides.y * boxH }} />}
    </div>
  );
}
