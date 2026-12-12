import { ChevronFirst, ChevronLast, Pause, Play, SkipBack, SkipForward, StepBack, StepForward, Volume2, VolumeX } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { timecode } from "@/lib/utils";
import { useEditor, useFps } from "@/stores/editor";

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
  const inUs = useEditor((s) => s.inUs);
  const outUs = useEditor((s) => s.outUs);
  const fps = useFps();
  const { setPlaying, setPlayhead } = useEditor.getState();
  const frame = 1e6 / fps;

  return (
    <div className="flex h-11 shrink-0 items-center gap-1 border-t border-border bg-panel px-3">
      <div className="w-40 font-mono text-[13px] tabular-nums text-fg">{timecode(t, fps)}</div>
      <div className="flex flex-1 items-center justify-center gap-0.5">
        <Tip content="Go to start" shortcut="Home"><Button variant="ghost" size="icon-sm" onClick={() => setPlayhead(0)}><ChevronFirst /></Button></Tip>
        <Tip content="Previous part boundary" shortcut="↑"><Button variant="ghost" size="icon-sm" onClick={() => jumpBoundary(-1)}><SkipBack /></Button></Tip>
        <Tip content="Back one frame" shortcut="←"><Button variant="ghost" size="icon-sm" onClick={() => setPlayhead(t - frame)}><StepBack /></Button></Tip>
        <Tip content={playing ? "Pause" : "Play"} shortcut="Space">
          <Button variant="primary" size="icon" className="mx-1 rounded-full" disabled={total === 0} onClick={() => setPlaying(!playing)}>{playing ? <Pause /> : <Play className="translate-x-px" />}</Button>
        </Tip>
        <Tip content="Forward one frame" shortcut="→"><Button variant="ghost" size="icon-sm" onClick={() => setPlayhead(t + frame)}><StepForward /></Button></Tip>
        <Tip content="Next part boundary" shortcut="↓"><Button variant="ghost" size="icon-sm" onClick={() => jumpBoundary(1)}><SkipForward /></Button></Tip>
        <Tip content="Go to end" shortcut="End"><Button variant="ghost" size="icon-sm" onClick={() => setPlayhead(total)}><ChevronLast /></Button></Tip>
      </div>
      <div className="flex w-40 items-center justify-end gap-2">
        {(inUs !== null || outUs !== null) && <span className="text-[10px] text-faint tabular-nums">I/O {inUs !== null ? timecode(inUs, fps).slice(3, 8) : "--"}–{outUs !== null ? timecode(outUs, fps).slice(3, 8) : "--"}</span>}
        <button onClick={() => setVolume(volume > 0 ? 0 : 1)} className="text-muted hover:text-fg" aria-label="Mute">{volume > 0 ? <Volume2 className="size-4" /> : <VolumeX className="size-4" />}</button>
        <Slider className="w-16" value={volume * 100} min={0} max={100} onChange={(v) => setVolume(v / 100)} />
      </div>
      <div className="w-24 text-right font-mono text-[11px] text-faint tabular-nums">{timecode(total, fps).slice(0, 8)}</div>
    </div>
  );
}
