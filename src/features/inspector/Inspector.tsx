import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { useState } from "react";
import { ArrowLeft, ArrowRight, Copy, FolderSearch, RefreshCw, Scissors, Share, Trash2, Volume2, VolumeX } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Field, Row, SectionTitle, Segmented, Select, Slider } from "@/components/ui/controls";
import { CommitSlider } from "@/components/CommitSlider";
import { api } from "@/ipc/api";
import { duration, errorMessage, uid } from "@/lib/utils";
import { useApp } from "@/stores/app";
import { useEditor, useFps, useFrameSize } from "@/stores/editor";
import { JOIN_OPTIONS } from "@/features/transitions/TransitionsPanel";
import { SuggestionCard } from "@/features/review/ReviewPanel";
import { addOverlay, removeOverlay } from "@/features/overlays/commit";
import { deleteSelection, duplicatePart, movePart, setPartSpeed, setPartVolume } from "@/features/timeline/actions";
import { TimeInput } from "./TimeInput";
import { OverlayInspector } from "./OverlayInspector";
import { MusicInspector } from "./MusicInspector";
import { ResizeHandleClass, usePanelWidth } from "@/hooks/usePanelWidth";

function Stat({ k, v }: { k: string; v: React.ReactNode }) {
  return <div className="flex justify-between gap-3 py-0.5 text-[11px]"><span className="text-faint">{k}</span><span className="truncate text-right text-muted tabular-nums">{v}</span></div>;
}

function PartInspector({ partId }: { partId: string }) {
  const snap = useEditor((s) => s.snapshot);
  const assets = useEditor((s) => s.assets);
  const suggestions = useEditor((s) => s.suggestions);
  const project = useEditor((s) => s.project);
  const edit = useEditor((s) => s.edit);
  const fps = useFps();
  const part = snap?.timeline.parts.find((p) => p.id === partId);
  const idx = snap?.timeline.parts.findIndex((p) => p.id === partId) ?? -1;
  const asset = assets.find((a) => a.id === part?.assetId);
  if (!part || !asset) return <div className="p-4 text-xs text-faint">Part not found.</div>;
  const a = asset.analysis;
  const sugg = suggestions.filter((s) => s.assetId === asset.id && s.status !== "stale");
  const setTrim = (inUs: number, outUs: number) => {
    const i = Math.max(0, Math.min(inUs, part.assetDurationUs - 500_000));
    const o = Math.min(part.assetDurationUs, Math.max(outUs, i + 500_000));
    void edit({ type: "setTrim", partId: part.id, sourceInUs: i, sourceOutUs: o });
  };
  const vfr = asset.info.variableFrameRate;
  return (
    <div className="space-y-5 p-4">
      <div>
        <div className="text-[10px] font-semibold uppercase tracking-wider text-accent">Part {idx + 1}</div>
        <div className="mt-0.5 break-all text-[13px] font-medium">{asset.displayName}</div>
      </div>
      <section>
        <SectionTitle>Trim</SectionTitle>
        <div className="grid grid-cols-2 gap-2">
          <Field label="Start at (source)"><TimeInput us={part.sourceInUs} fps={fps} onCommit={(v) => setTrim(v, part.sourceOutUs)} /></Field>
          <Field label="End at (source)"><TimeInput us={part.sourceOutUs} fps={fps} onCommit={(v) => setTrim(part.sourceInUs, v)} /></Field>
        </div>
        <div className="mt-2 flex flex-wrap gap-1.5">
          <Button size="sm" variant="ghost" onClick={() => setTrim(0, part.assetDurationUs)}>Reset to full part</Button>
          {a?.speechStartUs != null && a?.speechEndUs != null && (
            <Button size="sm" variant="ghost" onClick={() => setTrim(Math.max(0, a.speechStartUs! - 400_000), Math.min(part.assetDurationUs, a.speechEndUs! + 800_000))}><Scissors /> Fit to speech</Button>
          )}
        </div>
        <div className="mt-2 text-[11px] text-muted">Kept {duration(part.sourceOutUs - part.sourceInUs, true)} of {duration(part.assetDurationUs, true)}</div>
      </section>
      <PartClipControls partId={part.id} speed={part.speed} volume={part.volume} index={idx} count={snap?.timeline.parts.length ?? 0} />
      {sugg.length > 0 && (
        <section>
          <SectionTitle>Suggestions</SectionTitle>
          <div className="space-y-2">{sugg.map((s) => <SuggestionCard key={s.id} s={s} compact />)}</div>
        </section>
      )}
      <section>
        <SectionTitle action={<Button size="sm" variant="ghost" onClick={async () => {
          if (!project) return;
          try { await api.startAnalysis(project.id, [asset.id]); toast("Re-analyzing the edges…"); } catch (e) { toast.error(errorMessage(e)); }
        }}><RefreshCw /> Re-analyze</Button>}>Edge analysis</SectionTitle>
        {a ? (
          <div>
            <Stat k="Speech" v={a.speechStartUs != null ? `${duration(a.speechStartUs, true)} – ${duration(a.speechEndUs ?? 0, true)}` : "not found (kept whole)"} />
            {a.levels && <>
              <Stat k="Noise floor" v={`${a.levels.noiseFloorDb.toFixed(1)} dBFS`} />
              <Stat k="Speech level" v={`${a.levels.speechDb.toFixed(1)} dBFS`} />
              <Stat k="Threshold" v={`${a.levels.thresholdDb.toFixed(1)} dBFS`} />
              <Stat k="Contrast" v={a.levels.reliable ? "reliable" : "low — review"} />
            </>}
            {a.notes.map((n) => <div key={n} className="mt-1 text-[11px] text-faint">{n}</div>)}
          </div>
        ) : <div className="text-[11px] text-faint">{asset.analysisStatus === "failed" ? "Analysis failed — the part is kept whole." : "Analyzing…"}</div>}
      </section>
      <section>
        <SectionTitle>Media</SectionTitle>
        <Stat k="Duration" v={duration(asset.durationUs, true)} />
        <Stat k="Video" v={`${asset.info.width}×${asset.info.height} · ${asset.info.videoCodec} · ${(asset.info.fpsNum / Math.max(1, asset.info.fpsDen)).toFixed(2)} fps${vfr ? " VFR" : ""}`} />
        <Stat k="Audio" v={asset.info.audio.length ? asset.info.audio.map((x) => `${x.codec} ${x.channels}ch${x.title ? ` (${x.title})` : ""}`).join(", ") : "none"} />
        <Stat k="Container" v={asset.info.container} />
        {asset.info.chapters.length > 0 && <Stat k="Chapters" v={asset.info.chapters.length} />}
        <div className="mt-2 flex gap-1.5">
          <Button size="sm" variant="ghost" onClick={() => void revealItemInDir(asset.path)}><FolderSearch /> Show in Finder</Button>
        </div>
      </section>
      <Button size="sm" variant="danger" className="w-full" onClick={() => void deleteSelection()}><Trash2 /> Remove part from timeline</Button>
    </div>
  );
}

function JoinInspector({ index }: { index: number }) {
  const snap = useEditor((s) => s.snapshot);
  const edit = useEditor((s) => s.edit);
  const j = snap?.timeline.joins[index];
  const jl = snap?.layout.joins[index];
  if (!j || !jl) return null;
  return (
    <div className="space-y-5 p-4">
      <div>
        <div className="text-[10px] font-semibold uppercase tracking-wider text-transition">Join</div>
        <div className="mt-0.5 text-[13px] font-medium">Part {index + 1} → Part {index + 2}</div>
      </div>
      <Field label="Style"><Segmented value={j.kind} options={JOIN_OPTIONS} onChange={(k) => void edit({ type: "setJoin", index, kind: k, durationUs: j.durationUs || 400_000 })} /></Field>
      {j.kind !== "cut" && (
        <Field label="Duration" hint={jl.flashUs > 0 ? `Speech on both sides, so nothing can overlap: plays as a quick ${(jl.flashUs / 1e6).toFixed(2)}s dip through black. No time removed, audio untouched.` : jl.clamped ? `Plays as ${(jl.effectiveUs / 1e6).toFixed(2)}s — shortened so no speech overlaps.` : "Shortened automatically if it would overlap speech."}>
          <CommitSlider value={j.durationUs / 1000} min={100} max={2000} onCommit={(v) => void edit({ type: "setJoin", index, kind: j.kind, durationUs: v * 1000 })} />
        </Field>
      )}
      <div className="space-y-0.5">
        {jl.speechGapUs != null && <Stat k="Pause (last word → next word)" v={`${(jl.speechGapUs / 1e6).toFixed(2)} s`} />}
        {jl.tightenedUs > 0 && <Stat k="Extra silence removed" v={`${(jl.tightenedUs / 1e6).toFixed(2)} s`} />}
        {jl.speechGapUs == null && <div className="text-[11px] text-faint">Speech edges unknown on one side — silence is kept as trimmed.</div>}
      </div>
      <Button size="sm" variant="secondary" onClick={() => void edit({ type: "setAllJoins", kind: j.kind, durationUs: j.durationUs })}>Apply to all joins</Button>
    </div>
  );
}

function ProjectInspector() {
  const snap = useEditor((s) => s.snapshot);
  const project = useEditor((s) => s.project);
  const edit = useEditor((s) => s.edit);
  const { w, h } = useFrameSize();
  const fps = useFps();
  if (!snap || !project) return null;
  const t = snap.timeline;
  const srcTotal = t.parts.reduce((acc, p) => acc + p.assetDurationUs, 0);
  return (
    <div className="space-y-5 p-4">
      <div>
        <div className="text-[10px] font-semibold uppercase tracking-wider text-muted">Lecture</div>
        <div className="mt-0.5 text-[13px] font-medium">{project.name}</div>
      </div>
      <section>
        <Stat k="Output length" v={duration(snap.layout.totalUs, true)} />
        <Stat k="Recorded" v={duration(srcTotal, true)} />
        <Stat k="Removed" v={duration(Math.max(0, srcTotal - snap.layout.totalUs), true)} />
        <Stat k="Parts" v={t.parts.length} />
        <Stat k="Overlays" v={t.overlays.length} />
        <Stat k="Frame" v={`${w}×${h} · ${fps.toFixed(2)} fps`} />
      </section>
      <section className="space-y-3">
        <SectionTitle>Fades</SectionTitle>
        <Field label="Fade in"><CommitSlider value={t.fadeInUs / 1000} min={0} max={3000} onCommit={(v) => void edit({ type: "setFades", fadeInUs: v * 1000, fadeOutUs: t.fadeOutUs })} /></Field>
        <Field label="Fade out"><CommitSlider value={t.fadeOutUs / 1000} min={0} max={3000} onCommit={(v) => void edit({ type: "setFades", fadeInUs: t.fadeInUs, fadeOutUs: v * 1000 })} /></Field>
      </section>
      <Row label="Ready to export?"><Button size="sm" variant="primary" disabled={!t.parts.length} onClick={() => useApp.getState().setExportOpen(true)}><Share /> Export</Button></Row>
      <p className="text-[11px] text-faint">Select a part, join or overlay on the timeline to edit it here.</p>
    </div>
  );
}

export function Inspector() {
  const selection = useEditor((s) => s.selection);
  const overlay = useEditor((s) => (selection?.type === "overlay" ? s.snapshot?.timeline.overlays.find((o) => o.id === selection.id) : undefined));
  const panel = usePanelWidth("right", 320, 260, 520, "left");
  const music = useEditor((s) => (selection?.type === "music" ? s.snapshot?.timeline.music.find((m) => m.id === selection.id) : undefined));
  const title = selection?.type === "part" ? "Part" : selection?.type === "join" ? "Transition" : selection?.type === "overlay" && overlay ? "Overlay" : music ? "Music" : "Lecture";
  return (
    <aside className="relative flex shrink-0 flex-col border-l border-border bg-panel" style={{ width: panel.width }}>
      <div role="separator" aria-label="Resize properties panel" title="Drag to resize · double-click to reset" onPointerDown={panel.onPointerDown} onDoubleClick={panel.reset} className={ResizeHandleClass("left")}>
        <div className="mx-auto h-full w-px bg-transparent transition-colors group-hover:bg-accent" />
      </div>
      <div className="flex h-9 shrink-0 items-center justify-between border-b border-border px-4">
        <span className="text-[11px] font-semibold uppercase tracking-wider text-muted">Properties</span>
        <span className="text-[11px] text-faint">{title}</span>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
      {selection?.type === "part" && <PartInspector partId={selection.id} />}
      {selection?.type === "join" && <JoinInspector index={selection.index} />}
      {music && <MusicInspector key={music.id} clip={music} />}
      {selection?.type === "overlay" && overlay && (
        <>
          <OverlayInspector key={overlay.id} overlay={overlay} />
          <div className="flex gap-2 px-4 pb-6">
            <Button size="sm" variant="secondary" className="flex-1" onClick={() => {
              const total = useEditor.getState().snapshot?.layout.totalUs ?? overlay.endUs;
              const len = overlay.endUs - overlay.startUs;
              const start = Math.max(0, Math.min(overlay.endUs, total - len));
              void addOverlay({ ...overlay, id: uid(), track: overlay.track, startUs: start, endUs: Math.min(total, start + len), rasterPath: null });
            }}><Copy /> Duplicate</Button>
            <Button size="sm" variant="danger" className="flex-1" onClick={() => void removeOverlay(overlay.id)}><Trash2 /> Delete</Button>
          </div>
        </>
      )}
      {(!selection || (selection.type === "overlay" && !overlay) || (selection.type === "music" && !music)) && <ProjectInspector />}
      </div>
    </aside>
  );
}

const SPEED_OPTS = [1, 1.25, 1.5, 2, 3, 4].map((v) => ({ value: String(v), label: v === 1 ? "Normal (1×)" : `${v}× faster` }));

/** Speed, audio volume / mute, duplicate and reorder for one part. */
function PartClipControls({ partId, speed, volume, index, count }: { partId: string; speed: number; volume: number; index: number; count: number }) {
  const [vol, setVol] = useState<number | null>(null);
  const shown = vol ?? Math.round(volume * 100);
  return (
    <section>
      <SectionTitle>Clip</SectionTitle>
      <Field label="Speed">
        <Select value={SPEED_OPTS.some((o) => o.value === String(speed)) ? String(speed) : "1"} options={SPEED_OPTS} onChange={(v) => void setPartSpeed(partId, Number(v))} />
      </Field>
      <Field label={volume === 0 ? "Audio · muted" : `Audio volume · ${shown}%`}>
        <div className="flex items-center gap-2">
          <Button size="icon-sm" variant="ghost" aria-label={volume === 0 ? "Unmute" : "Mute"} onClick={() => void setPartVolume(partId, volume === 0 ? 1 : 0)}>{volume === 0 ? <VolumeX /> : <Volume2 />}</Button>
          <Slider value={shown} min={0} max={200} step={5} onChange={setVol} onCommit={(v) => { setVol(null); void setPartVolume(partId, v / 100); }} />
        </div>
      </Field>
      <div className="mt-2 flex flex-wrap gap-1.5">
        <Button size="sm" variant="ghost" onClick={() => void duplicatePart(partId)}><Copy /> Duplicate</Button>
        <Button size="sm" variant="ghost" disabled={index <= 0} onClick={() => void movePart(partId, -1)}><ArrowLeft /> Earlier</Button>
        <Button size="sm" variant="ghost" disabled={index >= count - 1} onClick={() => void movePart(partId, 1)}><ArrowRight /> Later</Button>
      </div>
      <p className="mt-2 text-[11px] text-faint">Preview plays volume above 100% at 100%; the export applies the full level.</p>
    </section>
  );
}
