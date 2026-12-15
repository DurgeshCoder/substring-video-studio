import { useState } from "react";
import { Music, Trash2, Volume2, VolumeX } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Field, SectionTitle, Slider } from "@/components/ui/controls";
import type { MusicClip } from "@/ipc/types";
import { duration } from "@/lib/utils";
import { useFps } from "@/stores/editor";
import { removeMusic, updateMusic } from "@/features/music/music";
import { TimeInput } from "./TimeInput";

/** Volume, fades, position and trim of one background-music clip. */
export function MusicInspector({ clip }: { clip: MusicClip }) {
  const fps = useFps();
  const [vol, setVol] = useState<number | null>(null);
  const [fin, setFin] = useState<number | null>(null);
  const [fout, setFout] = useState<number | null>(null);
  const v = vol ?? Math.round(clip.volume * 100);
  const maxFade = Math.min(10, clip.durationUs / 1e6);
  return (
    <div className="space-y-5 p-4">
      <div>
        <div className="flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-wider text-music"><Music className="size-3" /> Background music</div>
        <div className="mt-0.5 break-all text-[13px] font-medium">{clip.name}</div>
        <div className="mt-0.5 text-[11px] text-faint">The music file is only read, never changed.</div>
      </div>
      <section>
        <SectionTitle>Volume</SectionTitle>
        <Field label={clip.volume === 0 ? "Muted" : `${v}%${v <= 30 ? " · sits under your voice" : v >= 60 ? " · may cover your voice" : ""}`}>
          <div className="flex items-center gap-2">
            <Button size="icon-sm" variant="ghost" aria-label={clip.volume === 0 ? "Unmute" : "Mute"} onClick={() => void updateMusic({ ...clip, volume: clip.volume === 0 ? 0.2 : 0 })}>{clip.volume === 0 ? <VolumeX /> : <Volume2 />}</Button>
            <Slider value={v} min={0} max={100} step={1} onChange={setVol} onCommit={(x) => { setVol(null); void updateMusic({ ...clip, volume: x / 100 }); }} />
          </div>
        </Field>
      </section>
      <section>
        <SectionTitle>Fades</SectionTitle>
        <Field label={`Fade in · ${((fin ?? clip.fadeInUs / 1e6)).toFixed(1)} s`}>
          <Slider value={fin ?? clip.fadeInUs / 1e6} min={0} max={maxFade} step={0.1} onChange={setFin} onCommit={(x) => { setFin(null); void updateMusic({ ...clip, fadeInUs: Math.round(x * 1e6) }); }} />
        </Field>
        <Field label={`Fade out · ${((fout ?? clip.fadeOutUs / 1e6)).toFixed(1)} s`}>
          <Slider value={fout ?? clip.fadeOutUs / 1e6} min={0} max={maxFade} step={0.1} onChange={setFout} onCommit={(x) => { setFout(null); void updateMusic({ ...clip, fadeOutUs: Math.round(x * 1e6) }); }} />
        </Field>
        <p className="mt-1 text-[11px] text-faint">The lecture fade-in/out also applies to the music.</p>
      </section>
      <section>
        <SectionTitle>Timing</SectionTitle>
        <div className="grid grid-cols-2 gap-2">
          <Field label="Starts at (lecture)"><TimeInput us={clip.startUs} fps={fps} onCommit={(x) => void updateMusic({ ...clip, startUs: Math.max(0, x) })} /></Field>
          <Field label="Length"><TimeInput us={clip.durationUs} fps={fps} onCommit={(x) => void updateMusic({ ...clip, durationUs: Math.max(200_000, Math.min(clip.assetDurationUs - clip.sourceInUs, x)) })} /></Field>
        </div>
        <div className="mt-2 text-[11px] text-muted">Plays {duration(clip.sourceInUs, true)} – {duration(clip.sourceInUs + clip.durationUs, true)} of {duration(clip.assetDurationUs, true)}</div>
      </section>
      <Button size="sm" variant="secondary" className="w-full" onClick={() => void removeMusic(clip.id)}><Trash2 /> Remove music</Button>
    </div>
  );
}
