import { AlertCircle, Lock } from "lucide-react";
import { DEFAULT_ANIM_US } from "@/lib/templates";
import { Button } from "@/components/ui/button";
import { Field, Segmented, SectionTitle, Switch, type Option } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { CommitSlider } from "@/components/CommitSlider";
import type { AnimKind, JoinKind } from "@/ipc/types";
import { cn } from "@/lib/utils";
import { useEditor } from "@/stores/editor";
import { useApp } from "@/stores/app";
import { updateOverlay } from "@/features/overlays/commit";

export const JOIN_OPTIONS: Option<JoinKind>[] = [
  { value: "crossfade", label: "Fade" },
  { value: "dip", label: "Black" },
  { value: "zoom", label: "Zoom" },
  { value: "blur", label: "Blur" },
  { value: "cut", label: "Cut" },
];
export const JOIN_LABEL: Record<JoinKind, string> = { crossfade: "Crossfade", dip: "Black fade", zoom: "Zoom in", blur: "Blur", cut: "Cut" };
export const ANIM_OPTIONS: Option<AnimKind>[] = [
  { value: "none", label: "None" },
  { value: "fade", label: "Fade" },
  { value: "slideUp", label: "Slide ↑" },
  { value: "slideLeft", label: "Slide ←" },
  { value: "slideDown", label: "Slide ↓" },
  { value: "slideRight", label: "Slide →" },
  { value: "zoom", label: "Zoom" },
  { value: "pop", label: "Pop" },
  { value: "blur", label: "Blur" },
];

export function TransitionsPanel() {
  const snap = useEditor((s) => s.snapshot);
  const edit = useEditor((s) => s.edit);
  const selection = useEditor((s) => s.selection);
  const setSelection = useEditor((s) => s.setSelection);
  const settings = useApp((s) => s.settings);
  if (!snap) return null;
  const t = snap.timeline;
  const l = snap.layout;
  const first = t.joins[0];
  const selectedOverlay = selection?.type === "overlay" ? t.overlays.find((o) => o.id === selection.id) : undefined;

  return (
    <div className="space-y-6 p-3">
      <section>
        <SectionTitle>Lecture fades</SectionTitle>
        <div className="space-y-3">
          <Field label="Fade in from black" hint={l.fadeIn.audioUs < l.fadeIn.videoUs ? `Audio fade limited to ${(l.fadeIn.audioUs / 1e6).toFixed(2)}s so the first word stays clear` : undefined}>
            <CommitSlider value={t.fadeInUs / 1000} min={0} max={3000} onCommit={(v) => void edit({ type: "setFades", fadeInUs: v * 1000, fadeOutUs: t.fadeOutUs })} />
          </Field>
          <Field label="Fade out to black" hint={l.fadeOut.audioUs < l.fadeOut.videoUs ? `Audio fade limited to ${(l.fadeOut.audioUs / 1e6).toFixed(2)}s so the last word stays clear` : undefined}>
            <CommitSlider value={t.fadeOutUs / 1000} min={0} max={3000} onCommit={(v) => void edit({ type: "setFades", fadeInUs: t.fadeInUs, fadeOutUs: v * 1000 })} />
          </Field>
        </div>
      </section>

      <section>
        <SectionTitle>Joins between parts</SectionTitle>
        {t.joins.length === 0 ? <p className="text-xs text-faint">Import two or more parts to set joins.</p> : (
          <>
            <div className="mb-4 rounded-lg border border-border bg-raised/40 p-3">
              <div className="flex items-center justify-between">
                <span className="text-xs font-medium">Natural pause between parts</span>
                <Switch checked={t.joinPauseUs > 0} onChange={(v) => void edit({ type: "setJoinPause", pauseUs: v ? (settings?.editing.joinPauseMs || 700) * 1000 : 0 })} />
              </div>
              <p className="mt-1 text-[11px] text-faint">Shortens leftover silence at each join so the gap between the last word and the next feels like a normal sentence pause, and softens breath or hum in that gap. Speech is never touched.</p>
              {t.joinPauseUs > 0 && (
                <div className="mt-2">
                  <CommitSlider value={t.joinPauseUs / 1000} min={300} max={1500} onCommit={(v) => void edit({ type: "setJoinPause", pauseUs: v * 1000 })} />
                </div>
              )}
            </div>
            <Field label="Style for all joins">
              <Segmented value={first?.kind ?? "crossfade"} options={JOIN_OPTIONS}
                onChange={(k) => void edit({ type: "setAllJoins", kind: k, durationUs: first?.durationUs || (settings?.editing.joinMs ?? 400) * 1000 })} />
            </Field>
            <div className="mt-3">
              <Field label="Duration for all joins" hint="Light and quick works best for lectures (0.3–0.6 s). It is shortened automatically so no speech is overlapped.">
                <CommitSlider value={(first?.durationUs ?? 400_000) / 1000} min={100} max={2000} disabled={first?.kind === "cut"}
                  onCommit={(v) => void edit({ type: "setAllJoins", kind: first?.kind ?? "crossfade", durationUs: v * 1000 })} />
              </Field>
            </div>
            <div className="mt-4 space-y-1">
              {l.joins.map((j, i) => (
                <button key={i} onClick={() => setSelection({ type: "join", index: i })}
                  className={cn("flex w-full items-center gap-2 rounded-md border border-transparent px-2 py-1.5 text-left text-xs hover:bg-hover", selection?.type === "join" && selection.index === i && "border-transition/50 bg-transition/10")}>
                  <span className="size-2 rotate-45 bg-transition" />
                  <span className="flex-1">Part {i + 1} → {i + 2}</span>
                  <span className="text-muted">{j.kind === "cut" ? "Cut" : j.flashUs > 0 ? `Quick dip ${(j.flashUs / 1e6).toFixed(2)}s` : `${j.kind === "dip" ? "Dip" : "Crossfade"} ${(j.effectiveUs / 1e6).toFixed(2)}s`}{j.speechGapUs != null && <span className="text-faint"> · pause {(j.speechGapUs / 1e6).toFixed(2)}s</span>}</span>
                  {j.clamped && <Tip content={`Shortened from ${(j.requestedUs / 1e6).toFixed(2)}s to protect speech`}><AlertCircle className="size-3.5 text-review" /></Tip>}
                </button>
              ))}
            </div>
          </>
        )}
      </section>

      <section>
        <SectionTitle>Overlay animation</SectionTitle>
        {!selectedOverlay ? <p className="text-xs text-faint">Select an overlay on the timeline to set its in/out animation.</p> : (
          <div className="space-y-3">
            <Field label="In"><Segmented value={selectedOverlay.animIn.kind} options={ANIM_OPTIONS} onChange={(k) => void updateOverlay({ ...selectedOverlay, animIn: { kind: k, durationUs: selectedOverlay.animIn.durationUs || DEFAULT_ANIM_US } })} /></Field>
            <Field label="Out"><Segmented value={selectedOverlay.animOut.kind} options={ANIM_OPTIONS} onChange={(k) => void updateOverlay({ ...selectedOverlay, animOut: { kind: k, durationUs: selectedOverlay.animOut.durationUs || DEFAULT_ANIM_US } })} /></Field>
            <Button size="sm" variant="ghost" onClick={() => {
              const ops = t.overlays.filter((o) => o.id !== selectedOverlay.id).map((o) => ({ type: "updateOverlay" as const, overlay: { ...o, animIn: { ...selectedOverlay.animIn }, animOut: { ...selectedOverlay.animOut } } }));
              if (ops.length) void edit({ type: "batch", ops, label: "Apply animation to all overlays" });
            }}>Apply to all overlays</Button>
          </div>
        )}
      </section>

      <section>
        <SectionTitle>Later builds</SectionTitle>
        {["Wipes, zooms & stylised transitions", "Background music ducking"].map((n) => (
          <Tip key={n} content="Available in a later build"><div className="mb-1 flex cursor-not-allowed items-center gap-2 rounded-md border border-border px-2 py-1.5 text-[11px] text-faint opacity-60"><span className="flex-1">{n}</span><Lock className="size-3" /></div></Tip>
        ))}
      </section>
    </div>
  );
}
