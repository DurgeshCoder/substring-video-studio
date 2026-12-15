import { useState } from "react";
import { Eye, EyeOff, Film, Image as ImageIcon, Lock, Music, Plus, Trash2, Type, Unlock, VolumeX } from "lucide-react";
import { Tip } from "@/components/ui/tooltip";
import { IconMenu, MenuItem, MenuLabel } from "@/components/ui/menu";
import { patchTrack, removeTrack, trackInfo } from "./tracks";
import { useTimelineMenu } from "./ContextMenu";
import type { MusicClip, Overlay } from "@/ipc/types";
import { cn } from "@/lib/utils";
import { TEXT_TEMPLATES } from "@/lib/templates";
import { useEditor } from "@/stores/editor";
import { updateOverlay } from "@/features/overlays/commit";
import { createFromPayload, pickImage } from "@/features/overlays/create";
import { addClipFromDialog, trimClip } from "@/features/overlays/clip";
import { MIN_MUSIC_US, addMusicFromDialog, updateMusic } from "@/features/music/music";
import { OVERLAY_ROW_H, snapUs } from "./geometry";
import { Row } from "./Timeline";

const MIN_US = 200_000;
type Mode = "move" | "start" | "end";
interface Draft { id: string; startUs: number; endUs: number; track: number; sourceInUs?: number }

/** Snap targets: lecture bounds, part edges, playhead and every other item on any track. */
function snapTargets(ignoreId: string): number[] {
  const st = useEditor.getState();
  const t = st.snapshot?.timeline;
  const l = st.snapshot?.layout;
  return [0, l?.totalUs ?? 0, st.playheadUs, ...(l?.parts.flatMap((p) => [p.outStartUs, p.outEndUs]) ?? []),
    ...(t?.overlays ?? []).filter((q) => q.id !== ignoreId).flatMap((q) => [q.startUs, q.endUs]),
    ...(t?.music ?? []).filter((m) => m.id !== ignoreId).flatMap((m) => [m.startUs, m.startUs + m.durationUs])];
}

/**
 * The tracks above the lecture. Every track holds any mix of text, images,
 * video clips and audio; drag items along and between tracks, drag their edges to trim.
 */
export function OverlayTracks({ pps, rows }: { pps: number; rows: number }) {
  const timeline = useEditor((s) => s.snapshot?.timeline);
  const overlays = timeline?.overlays ?? [];
  const music = timeline?.music ?? [];
  const layout = useEditor((s) => s.snapshot?.layout);
  const selection = useEditor((s) => s.selection);
  const [draft, setDraft] = useState<Draft | null>(null);
  const x = (us: number) => (us / 1e6) * pps;
  const total = layout?.totalUs ?? 0;

  /** Rows render top = highest track, so moving up increases the track number. */
  const trackAt = (from: number, dy: number, keep: number) => {
    const k = Math.min(rows - 1, Math.max(0, from - Math.round(dy / OVERLAY_ROW_H)));
    return trackInfo(timeline, k).locked ? keep : k; // never drop onto a locked track
  };

  const startOverlay = (e: React.PointerEvent, o: Overlay, mode: Mode) => {
    e.stopPropagation();
    e.preventDefault();
    const st = useEditor.getState();
    st.setSelection({ type: "overlay", id: o.id });
    if (trackInfo(timeline, o.track).locked) return;
    const end = total || o.endUs;
    const targets = snapTargets(o.id);
    const sx = e.clientX, sy = e.clientY;
    const len = o.endUs - o.startUs;
    let cur: Overlay = o;
    const move = (ev: PointerEvent) => {
      const d = ((ev.clientX - sx) / pps) * 1e6;
      if (mode === "move") {
        let s = Math.min(Math.max(0, o.startUs + d), Math.max(0, end - len));
        const a = snapUs(s, targets, pps, st.snapping), b = snapUs(s + len, targets, pps, st.snapping);
        if (a.snapped !== null) s = a.us; else if (b.snapped !== null) s = b.us - len;
        s = Math.round(Math.max(0, s));
        cur = { ...o, startUs: s, endUs: s + len, track: trackAt(o.track, ev.clientY - sy, cur.track) };
      } else if (o.kind === "video") {
        // Clips trim like media: the start edge also moves the in-point in the file.
        const raw = (mode === "start" ? o.startUs : o.endUs) + d;
        cur = trimClip(o, mode, snapUs(raw, targets, pps, st.snapping).us, end);
      } else if (mode === "start") {
        const s = snapUs(Math.min(Math.max(0, o.startUs + d), o.endUs - MIN_US), targets, pps, st.snapping).us;
        cur = { ...o, startUs: Math.round(Math.min(Math.max(0, s), o.endUs - MIN_US)) };
      } else {
        const s = snapUs(Math.max(Math.min(end, o.endUs + d), o.startUs + MIN_US), targets, pps, st.snapping).us;
        cur = { ...o, endUs: Math.round(Math.max(Math.min(end, s), o.startUs + MIN_US)) };
      }
      setDraft({ id: o.id, startUs: cur.startUs, endUs: cur.endUs, track: cur.track });
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      if (cur !== o && (cur.startUs !== o.startUs || cur.endUs !== o.endUs || cur.track !== o.track)) {
        // Keep animation lengths within the new duration.
        const dur = cur.endUs - cur.startUs;
        const fit = (a: Overlay["animIn"]) => ({ ...a, durationUs: Math.min(a.durationUs, Math.floor(dur / 2)) });
        void updateOverlay({ ...cur, animIn: fit(cur.animIn), animOut: fit(cur.animOut) }).finally(() => setDraft(null));
      } else setDraft(null);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const startAudio = (e: React.PointerEvent, c: MusicClip, mode: Mode) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    const st = useEditor.getState();
    st.setSelection({ type: "music", id: c.id });
    if (trackInfo(timeline, c.track).locked) return;
    const targets = snapTargets(c.id);
    const sx = e.clientX, sy = e.clientY;
    let cur = c;
    const move = (ev: PointerEvent) => {
      const d = ((ev.clientX - sx) / pps) * 1e6;
      if (mode === "move") {
        let s = Math.max(0, c.startUs + d);
        const a = snapUs(s, targets, pps, st.snapping), b = snapUs(s + c.durationUs, targets, pps, st.snapping);
        if (a.snapped !== null) s = a.us; else if (b.snapped !== null) s = b.us - c.durationUs;
        cur = { ...c, startUs: Math.round(Math.max(0, s)), track: trackAt(c.track, ev.clientY - sy, cur.track) };
      } else if (mode === "start") {
        // Trim the head: the sound keeps its place in time, playback starts later in the file.
        const lo = Math.max(-c.sourceInUs, -c.startUs), hi = c.durationUs - MIN_MUSIC_US;
        let dd = Math.min(hi, Math.max(lo, d));
        const s = snapUs(c.startUs + dd, targets, pps, st.snapping);
        if (s.snapped !== null) dd = Math.min(hi, Math.max(lo, s.us - c.startUs));
        cur = { ...c, startUs: Math.round(c.startUs + dd), sourceInUs: Math.round(c.sourceInUs + dd), durationUs: Math.round(c.durationUs - dd) };
      } else {
        const maxDur = c.assetDurationUs - c.sourceInUs;
        let end = c.startUs + Math.min(maxDur, Math.max(MIN_MUSIC_US, c.durationUs + d));
        const s = snapUs(end, targets, pps, st.snapping);
        if (s.snapped !== null) end = s.us;
        cur = { ...c, durationUs: Math.round(Math.min(maxDur, Math.max(MIN_MUSIC_US, end - c.startUs))) };
      }
      setDraft({ id: c.id, startUs: cur.startUs, endUs: cur.startUs + cur.durationUs, track: cur.track });
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      if (cur !== c) void updateMusic(cur).finally(() => setDraft(null));
      else setDraft(null);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const edges = (onStart: (e: React.PointerEvent) => void, onEnd: (e: React.PointerEvent) => void) => <>
    <div onPointerDown={onStart} className="absolute inset-y-0 left-0 w-1.5 cursor-ew-resize hover:bg-white/60" title="Drag to trim the start" />
    <div onPointerDown={onEnd} className="absolute inset-y-0 right-0 w-1.5 cursor-ew-resize hover:bg-white/60" title="Drag to trim the end" />
  </>;

  return (
    <>
      {Array.from({ length: rows }).map((_, k) => {
        const track = rows - 1 - k;
        const on = (id: string, t: number) => (draft?.id === id ? draft.track : t) === track;
        const items = overlays.filter((o) => on(o.id, o.track));
        const sounds = music.filter((m) => on(m.id, m.track));
        const locked = trackInfo(timeline, track).locked;
        return (
          <Row key={track} label="" icon={null} height={OVERLAY_ROW_H} drop track={track} dim={trackInfo(timeline, track).hidden}
            header={<TrackHeader index={track} empty={items.length === 0 && sounds.length === 0} />}>
            {k === rows - 1 && overlays.length === 0 && music.length === 0 && (
              <div className="pointer-events-none absolute inset-y-0 left-2 flex items-center text-[10px] text-faint">Drag a text template or image here, or use + for text, images, video clips and audio</div>
            )}
            {items.map((o) => {
              const d = draft?.id === o.id ? draft : o;
              const w = Math.max(6, x(d.endUs - d.startUs));
              const selected = selection?.type === "overlay" && selection.id === o.id;
              const video = o.kind === "video";
              return (
                <div key={o.id} onPointerDown={(e) => { if (e.button === 0) startOverlay(e, o, "move"); }}
                  onContextMenu={(e) => { e.preventDefault(); useEditor.getState().setSelection({ type: "overlay", id: o.id }); useTimelineMenu.getState().open(e.clientX, e.clientY, { type: "overlay", id: o.id }); }}
                  className={cn("group absolute inset-y-[3px] flex items-center overflow-hidden rounded border text-[10px]",
                    locked ? "cursor-default" : "cursor-grab active:cursor-grabbing",
                    video
                      ? selected ? "border-white bg-clip/60 text-white" : "border-clip/70 bg-clip/30 text-fg hover:bg-clip/40"
                      : selected ? "border-white bg-overlay/60 text-white" : "border-overlay/70 bg-overlay/30 text-fg hover:bg-overlay/40")}
                  style={{ left: x(d.startUs), width: w }}>
                  {o.animIn.kind !== "none" && <div className="absolute inset-y-0 left-0 bg-gradient-to-r from-white/25 to-transparent" style={{ width: Math.min(w / 2, x(o.animIn.durationUs)) }} />}
                  {o.animOut.kind !== "none" && <div className="absolute inset-y-0 right-0 bg-gradient-to-l from-white/25 to-transparent" style={{ width: Math.min(w / 2, x(o.animOut.durationUs)) }} />}
                  <span className="relative flex min-w-0 items-center gap-1 px-1.5">
                    {o.kind === "text" ? <Type className="size-3 shrink-0" /> : video ? <Film className="size-3 shrink-0" /> : <ImageIcon className="size-3 shrink-0" />}
                    <span className="truncate">{o.kind === "text" ? o.text : o.name}</span>
                    {video && o.clip?.hasAudio && o.clip.volume > 0 && <span className="ml-1 shrink-0 text-faint tabular-nums">{Math.round(o.clip.volume * 100)}%</span>}
                  </span>
                  {edges((e) => startOverlay(e, o, "start"), (e) => startOverlay(e, o, "end"))}
                </div>
              );
            })}
            {sounds.map((m) => {
              const d = draft?.id === m.id ? draft : { startUs: m.startUs, endUs: m.startUs + m.durationUs };
              const w = Math.max(6, x(d.endUs - d.startUs));
              const selected = selection?.type === "music" && selection.id === m.id;
              return (
                <div key={m.id} onPointerDown={(e) => startAudio(e, m, "move")}
                  onContextMenu={(e) => { e.preventDefault(); useEditor.getState().setSelection({ type: "music", id: m.id }); useTimelineMenu.getState().open(e.clientX, e.clientY, { type: "music", id: m.id }); }}
                  className={cn("group absolute inset-y-[3px] overflow-hidden rounded border text-[10px]",
                    locked ? "cursor-default" : "cursor-grab active:cursor-grabbing",
                    selected ? "border-white bg-music/45 text-white" : "border-music/70 bg-music/25 text-fg hover:bg-music/35")}
                  style={{ left: x(d.startUs), width: w }} title={`${m.name} · ${Math.round(m.volume * 100)}%`}>
                  {m.fadeInUs > 0 && <div className="pointer-events-none absolute inset-y-0 left-0 bg-gradient-to-r from-black/40 to-transparent" style={{ width: Math.min(w, x(m.fadeInUs)) }} />}
                  {m.fadeOutUs > 0 && <div className="pointer-events-none absolute inset-y-0 right-0 bg-gradient-to-l from-black/40 to-transparent" style={{ width: Math.min(w, x(m.fadeOutUs)) }} />}
                  <span className="relative flex h-full min-w-0 items-center gap-1 px-1.5">
                    {m.volume === 0 ? <VolumeX className="size-3 shrink-0 text-remove" /> : <Music className="size-3 shrink-0" />}
                    <span className="truncate">{m.name}</span>
                    <span className="ml-1 shrink-0 text-faint tabular-nums">{Math.round(m.volume * 100)}%</span>
                  </span>
                  {edges((e) => startAudio(e, m, "start"), (e) => startAudio(e, m, "end"))}
                </div>
              );
            })}
          </Row>
        );
      })}
    </>
  );
}

/** Track name (double-click to rename), add item, hide, lock and remove-when-empty. */
function TrackHeader({ index, empty }: { index: number; empty: boolean }) {
  const timeline = useEditor((s) => s.snapshot?.timeline);
  const info = trackInfo(timeline, index);
  const [editing, setEditing] = useState(false);
  const btn = "grid size-4 shrink-0 place-items-center rounded text-faint hover:bg-hover hover:text-fg [&_svg]:size-3";
  const at = () => useEditor.getState().playheadUs;
  const addImage = async () => {
    const path = await pickImage();
    if (path) await createFromPayload({ kind: "image", path, label: "Image" }, at(), { track: index });
  };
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
      {!info.locked && (
        <IconMenu icon={<Plus />} label="Add to this track at the playhead" className="opacity-0 group-hover/row:opacity-100 data-[state=open]:opacity-100">
          <MenuLabel>Add at playhead</MenuLabel>
          <MenuItem icon={<Type />} onSelect={() => void createFromPayload({ kind: "textTemplate", templateId: TEXT_TEMPLATES[0].id, label: "Text" }, at(), { track: index })}>Text</MenuItem>
          <MenuItem icon={<ImageIcon />} onSelect={() => void addImage()}>Image…</MenuItem>
          <MenuItem icon={<Film />} onSelect={() => void addClipFromDialog(at(), index)}>Video clip…</MenuItem>
          <MenuItem icon={<Music />} onSelect={() => void addMusicFromDialog(at(), index)}>Audio (music, sound)…</MenuItem>
        </IconMenu>
      )}
      <Tip content={info.hidden ? "Show track" : "Hide track (also left out of export, audio included)"}>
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
