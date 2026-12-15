import { useState } from "react";
import { Eye, EyeOff, Image as ImageIcon, Lock, Trash2, Type, Unlock } from "lucide-react";
import { Tip } from "@/components/ui/tooltip";
import { patchTrack, removeTrack, trackInfo } from "./tracks";
import { useTimelineMenu } from "./ContextMenu";
import type { Overlay } from "@/ipc/types";
import { cn } from "@/lib/utils";
import { useEditor } from "@/stores/editor";
import { updateOverlay } from "@/features/overlays/commit";
import { OVERLAY_ROW_H, snapUs } from "./geometry";
import { Row } from "./Timeline";

const MIN_US = 200_000;
type Mode = "move" | "start" | "end";
interface Draft { id: string; startUs: number; endUs: number; track: number }

export function OverlayTracks({ pps, rows }: { pps: number; rows: number }) {
  const timeline = useEditor((s) => s.snapshot?.timeline);
  const overlays = timeline?.overlays ?? [];
  const layout = useEditor((s) => s.snapshot?.layout);
  const selection = useEditor((s) => s.selection);
  const [draft, setDraft] = useState<Draft | null>(null);
  const x = (us: number) => (us / 1e6) * pps;

  const start = (e: React.PointerEvent, o: Overlay, mode: Mode) => {
    e.stopPropagation();
    e.preventDefault();
    const st = useEditor.getState();
    st.setSelection({ type: "overlay", id: o.id });
    if (trackInfo(timeline, o.track).locked) return;
    const total = layout?.totalUs ?? o.endUs;
    const targets = [0, total, st.playheadUs, ...(layout?.parts.flatMap((p) => [p.outStartUs, p.outEndUs]) ?? []),
      ...overlays.filter((q) => q.id !== o.id).flatMap((q) => [q.startUs, q.endUs])];
    const sx = e.clientX, sy = e.clientY;
    const len = o.endUs - o.startUs;
    let cur: Draft = { id: o.id, startUs: o.startUs, endUs: o.endUs, track: o.track };
    const move = (ev: PointerEvent) => {
      const d = ((ev.clientX - sx) / pps) * 1e6;
      if (mode === "move") {
        let s = Math.min(Math.max(0, o.startUs + d), Math.max(0, total - len));
        const a = snapUs(s, targets, pps, st.snapping), b = snapUs(s + len, targets, pps, st.snapping);
        if (a.snapped !== null) s = a.us; else if (b.snapped !== null) s = b.us - len;
        // Rows render top = highest track, so moving up increases the track number.
        let track = Math.min(rows - 1, Math.max(0, o.track - Math.round((ev.clientY - sy) / OVERLAY_ROW_H)));
        if (trackInfo(timeline, track).locked) track = cur.track; // never drop onto a locked track
        cur = { ...cur, startUs: Math.round(Math.max(0, s)), endUs: Math.round(Math.max(0, s) + len), track };
      } else if (mode === "start") {
        const s = snapUs(Math.min(Math.max(0, o.startUs + d), o.endUs - MIN_US), targets, pps, st.snapping).us;
        cur = { ...cur, startUs: Math.round(Math.min(Math.max(0, s), o.endUs - MIN_US)) };
      } else {
        const s = snapUs(Math.max(Math.min(total, o.endUs + d), o.startUs + MIN_US), targets, pps, st.snapping).us;
        cur = { ...cur, endUs: Math.round(Math.max(Math.min(total, s), o.startUs + MIN_US)) };
      }
      setDraft(cur);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      if (cur.startUs !== o.startUs || cur.endUs !== o.endUs || cur.track !== o.track) {
        // Keep animation lengths within the new duration.
        const dur = cur.endUs - cur.startUs;
        const fit = (a: Overlay["animIn"]) => ({ ...a, durationUs: Math.min(a.durationUs, Math.floor(dur / 2)) });
        void updateOverlay({ ...o, startUs: cur.startUs, endUs: cur.endUs, track: cur.track, animIn: fit(o.animIn), animOut: fit(o.animOut) }).finally(() => setDraft(null));
      } else setDraft(null);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  return (
    <>
      {Array.from({ length: rows }).map((_, k) => {
        const track = rows - 1 - k;
        const items = overlays.filter((o) => (draft?.id === o.id ? draft.track : o.track) === track);
        return (
          <Row key={track} label="" icon={null} height={OVERLAY_ROW_H} drop track={track} dim={trackInfo(timeline, track).hidden}
            header={<TrackHeader index={track} empty={items.length === 0} />}>
            {items.length === 0 && k === 0 && overlays.length === 0 && (
              <div className="pointer-events-none absolute inset-y-0 left-2 flex items-center text-[10px] text-faint">Drag a text template or image here</div>
            )}
            {items.map((o) => {
              const d = draft?.id === o.id ? draft : o;
              const w = Math.max(6, x(d.endUs - d.startUs));
              const selected = selection?.type === "overlay" && selection.id === o.id;
              return (
                <div key={o.id} onPointerDown={(e) => { if (e.button === 0) start(e, o, "move"); }}
                  onContextMenu={(e) => { e.preventDefault(); useEditor.getState().setSelection({ type: "overlay", id: o.id }); useTimelineMenu.getState().open(e.clientX, e.clientY, { type: "overlay", id: o.id }); }}
                  className={cn("group absolute inset-y-[3px] flex items-center overflow-hidden rounded border text-[10px]",
                    trackInfo(timeline, o.track).locked ? "cursor-default" : "cursor-grab active:cursor-grabbing",
                    selected ? "border-white bg-overlay/60 text-white" : "border-overlay/70 bg-overlay/30 text-fg hover:bg-overlay/40")}
                  style={{ left: x(d.startUs), width: w }}>
                  {o.animIn.kind !== "none" && <div className="absolute inset-y-0 left-0 bg-gradient-to-r from-white/25 to-transparent" style={{ width: Math.min(w / 2, x(o.animIn.durationUs)) }} />}
                  {o.animOut.kind !== "none" && <div className="absolute inset-y-0 right-0 bg-gradient-to-l from-white/25 to-transparent" style={{ width: Math.min(w / 2, x(o.animOut.durationUs)) }} />}
                  <span className="relative flex min-w-0 items-center gap-1 px-1.5">
                    {o.kind === "text" ? <Type className="size-3 shrink-0" /> : <ImageIcon className="size-3 shrink-0" />}
                    <span className="truncate">{o.kind === "text" ? o.text : o.name}</span>
                  </span>
                  <div onPointerDown={(e) => start(e, o, "start")} className="absolute inset-y-0 left-0 w-1.5 cursor-ew-resize hover:bg-white/60" />
                  <div onPointerDown={(e) => start(e, o, "end")} className="absolute inset-y-0 right-0 w-1.5 cursor-ew-resize hover:bg-white/60" />
                </div>
              );
            })}
          </Row>
        );
      })}
    </>
  );
}

/** Track name (double-click to rename), hide, lock and remove-when-empty. */
function TrackHeader({ index, empty }: { index: number; empty: boolean }) {
  const timeline = useEditor((s) => s.snapshot?.timeline);
  const info = trackInfo(timeline, index);
  const [editing, setEditing] = useState(false);
  const btn = "grid size-4 shrink-0 place-items-center rounded text-faint hover:bg-hover hover:text-fg [&_svg]:size-3";
  return (
    <div className="flex min-w-0 flex-1 items-center gap-1">
      {editing ? (
        <input autoFocus defaultValue={timeline?.tracks?.[index]?.name ?? ""} placeholder={`Track ${index + 1}`} maxLength={40}
          className="h-5 min-w-0 flex-1 rounded border border-accent bg-bg px-1 text-[11px] text-fg outline-none"
          onBlur={(e) => { setEditing(false); if (e.target.value.trim() !== (timeline?.tracks?.[index]?.name ?? "")) void patchTrack(index, { name: e.target.value.trim() }); }}
          onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); if (e.key === "Escape") setEditing(false); e.stopPropagation(); }} />
      ) : (
        <span className={cn("min-w-0 flex-1 cursor-text truncate", info.hidden && "line-through opacity-60")} title="Double-click to rename" onDoubleClick={() => setEditing(true)}>{info.name}</span>
      )}
      <Tip content={info.hidden ? "Show track" : "Hide track (also left out of export)"}>
        <button className={cn(btn, info.hidden ? "text-review" : "opacity-0 group-hover/row:opacity-100")} onClick={() => void patchTrack(index, { hidden: !info.hidden })} aria-label="Hide track">{info.hidden ? <EyeOff /> : <Eye />}</button>
      </Tip>
      <Tip content={info.locked ? "Unlock track" : "Lock track"}>
        <button className={cn(btn, info.locked ? "text-accent" : "opacity-0 group-hover/row:opacity-100")} onClick={() => void patchTrack(index, { locked: !info.locked })} aria-label="Lock track">{info.locked ? <Lock /> : <Unlock />}</button>
      </Tip>
      {empty && (
        <Tip content="Remove empty track">
          <button className={cn(btn, "opacity-0 hover:text-remove group-hover/row:opacity-100")} onClick={() => void removeTrack(index)} aria-label="Remove track"><Trash2 /></button>
        </Tip>
      )}
    </div>
  );
}
