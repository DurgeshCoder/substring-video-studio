import { ChevronFirst, ChevronLast, Pause, Play, SkipBack, SkipForward, StepBack, StepForward, Volume2, VolumeX } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { timecode } from "@/lib/utils";
import { PREVIEW_RATES, useEditor, useFps } from "@/stores/editor";
import { cn } from "@/lib/utils";

/** Preview speed: review and edit at 1.25–2×; the export is not affected. */
function SpeedPicker() {
  const rate = useEditor((s) => s.previewRate);
  const setRate = useEditor((s) => s.setPreviewRate);
  return (
    <Tip content="Preview speed — watch faster while editing (export unchanged)" k="previewFaster">
      <div className="mr-2 flex items-center rounded-md border border-border bg-bg p-0.5" role="group" aria-label="Preview speed">
        {PREVIEW_RATES.map((r) => (
          <button key={r} onClick={() => setRate(r)} aria-pressed={rate === r}
            className={cn("h-5 rounded px-1.5 font-mono text-[10.5px] tabular-nums transition-colors", rate === r ? "bg-accent text-white" : "text-muted hover:bg-hover hover:text-fg")}>
            {r}×
          </button>
        ))}
      </div>
    </Tip>
  );
}

export function boundaries(): number[] {
  const l = useEditor.getState().snapshot?.layout;
  if (!l) return [];
  const b = new Set<number>([0, l.totalUs]);
  l.parts.forEach((p) => { b.add(p.outStartUs); b.add(p.outEndUs); });
  return [...b].sort((a, b2) => a - b2);
}

export function jumpBoundary(dir: 1 | -1) {
  const s = useEditor.getState();
  const t = s.playheadUs;
  const b = boundaries();
  const next = dir > 0 ? b.find((x) => x > t + 1000) : [...b].reverse().find((x) => x < t - 1000);
  if (next !== undefined) s.setPlayhead(next);
}

export function Transport({ volume, setVolume }: { volume: number; setVolume: (v: number) => void }) {
  const playing = useEditor((s) => s.playing);
  const t = useEditor((s) => s.playheadUs);
  const total = useEditor((s) => s.snapshot?.layout.totalUs ?? 0);
  const fps = useFps();
  const { setPlaying, setPlayhead } = useEditor.getState();
  const frame = 1e6 / fps;

  return (
    <div className="flex h-11 shrink-0 items-center gap-1 border-t border-border bg-panel px-3">
      <div className="w-40 font-mono text-[13px] tabular-nums text-fg">{timecode(t, fps)}</div>
      <div className="flex flex-1 items-center justify-center gap-0.5">
        <Tip content="Jump to beginning" k="toStart"><Button variant="ghost" size="icon-sm" onClick={() => setPlayhead(0)}><ChevronFirst /></Button></Tip>
        <Tip content="Previous clip" k="prevClip"><Button variant="ghost" size="icon-sm" onClick={() => jumpBoundary(-1)}><SkipBack /></Button></Tip>
        <Tip content="Step backward" k="stepBack"><Button variant="ghost" size="icon-sm" onClick={() => setPlayhead(t - frame)}><StepBack /></Button></Tip>
        <Tip content={playing ? "Pause" : "Play"} k="playPause">
          <Button variant="primary" size="icon" className="mx-1 rounded-full" disabled={total === 0} onClick={() => setPlaying(!playing)}>{playing ? <Pause /> : <Play className="translate-x-px" />}</Button>
        </Tip>
        <Tip content="Step forward" k="stepForward"><Button variant="ghost" size="icon-sm" onClick={() => setPlayhead(t + frame)}><StepForward /></Button></Tip>
        <Tip content="Next clip" k="nextClip"><Button variant="ghost" size="icon-sm" onClick={() => jumpBoundary(1)}><SkipForward /></Button></Tip>
        <Tip content="Jump to end" k="toEnd"><Button variant="ghost" size="icon-sm" onClick={() => setPlayhead(total)}><ChevronLast /></Button></Tip>
      </div>
      <SpeedPicker />
      <div className="flex w-32 items-center justify-end gap-2">
        <button onClick={() => setVolume(volume > 0 ? 0 : 1)} className="text-muted hover:text-fg" aria-label="Mute">{volume > 0 ? <Volume2 className="size-4" /> : <VolumeX className="size-4" />}</button>
        <Slider className="w-16" value={volume * 100} min={0} max={100} onChange={(v) => setVolume(v / 100)} />
      </div>
      <div className="w-24 text-right font-mono text-[11px] text-faint tabular-nums">{timecode(total, fps).slice(0, 8)}</div>
    </div>
  );
}
