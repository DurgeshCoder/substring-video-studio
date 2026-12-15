import { useEffect, useRef, useState } from "react";
import { DEFAULT_ANIM_US } from "@/lib/templates";
import { AlignCenter, AlignLeft, AlignRight, Bold, Italic, ImagePlus } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Field, Input, NumberInput, Row, SectionTitle, Segmented, Select, Slider, Switch } from "@/components/ui/controls";
import { CommitSlider } from "@/components/CommitSlider";
import { api } from "@/ipc/api";
import type { AnimKind, Overlay, TextStyle } from "@/ipc/types";
import { FONT_STACKS, textStyleOf } from "@/lib/raster";
import { cn, timecode } from "@/lib/utils";
import { useEditor, useFps } from "@/stores/editor";
import { frameSize, updateOverlay } from "@/features/overlays/commit";
import { trimClip } from "@/features/overlays/clip";
import { pickImage } from "@/features/overlays/create";
import { ANIM_OPTIONS } from "@/features/transitions/TransitionsPanel";
import { TimeInput } from "./TimeInput";

function Color({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return (
    <label className="relative inline-flex h-8 items-center gap-2 rounded-md border border-border bg-bg px-2 text-[11px] text-muted">
      <span className="size-4 rounded-sm border border-white/20" style={{ background: value }} />
      {value}
      <input type="color" value={value} onChange={(e) => onChange(e.target.value)} className="absolute inset-0 cursor-pointer opacity-0" />
    </label>
  );
}

export function OverlayInspector({ overlay }: { overlay: Overlay }) {
  const [o, setO] = useState(overlay);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pending = useRef<Overlay | null>(null);
  const fps = useFps();
  const total = useEditor((s) => s.snapshot?.layout.totalUs ?? 0);

  // Follow external changes (timeline drags, undo) when no local edit is pending.
  useEffect(() => { if (!pending.current) setO(overlay); }, [overlay]);
  useEffect(() => () => {
    if (timer.current) clearTimeout(timer.current);
    if (pending.current) void updateOverlay(pending.current);
  }, []);

  const flush = () => {
    if (timer.current) clearTimeout(timer.current);
    const p = pending.current;
    pending.current = null;
    if (p) void updateOverlay(p);
  };
  /** Local update; debounced commit for typing, immediate otherwise. */
  const change = (next: Overlay, debounce = false) => {
    setO(next);
    pending.current = next;
    if (timer.current) clearTimeout(timer.current);
    if (debounce) timer.current = setTimeout(flush, 450);
    else flush();
  };
  const st = textStyleOf(o);
  const setStyle = (patch: Partial<TextStyle>, debounce = false) => change({ ...o, style: { ...o.style, ...patch } }, debounce);
  const img = o.style as { radius?: number; borderColor?: string; borderWidth?: number; fit?: "contain" | "cover" };
  const dur = o.endUs - o.startUs;
  const anim = (which: "animIn" | "animOut", kind: AnimKind, d?: number) =>
    change({ ...o, [which]: { kind, durationUs: Math.min(Math.floor(dur / 2), d ?? (o[which].durationUs || DEFAULT_ANIM_US)) } });

  return (
    <div className="space-y-5 p-4">
      <div>
        <div className="text-[10px] font-semibold uppercase tracking-wider text-overlay">{o.kind === "text" ? "Text overlay" : o.kind === "video" ? "Video clip" : "Image overlay"}</div>
        <Input className="mt-1" value={o.name} onChange={(e) => change({ ...o, name: e.target.value }, true)} />
      </div>

      {o.kind === "text" ? (
        <section className="space-y-3">
          <SectionTitle>Text</SectionTitle>
          <textarea value={o.text ?? ""} rows={3} onChange={(e) => change({ ...o, text: e.target.value }, true)} onBlur={flush}
            className="w-full resize-y rounded-md border border-border bg-bg px-2.5 py-2 text-[13px] text-fg focus:border-accent focus:outline-none" placeholder="Type text (Hindi / English)" />
          <Field label="Font"><Select value={st.fontFamily} options={FONT_STACKS} onChange={(v) => setStyle({ fontFamily: v })} /></Field>
          <div className="grid grid-cols-2 gap-2">
            <Field label="Size (at 1080p)"><NumberInput value={st.fontSize} min={12} max={240} onChange={(v) => setStyle({ fontSize: v }, true)} suffix="px" /></Field>
            <Field label="Weight"><Select value={String(st.fontWeight) as "400"} onChange={(v) => setStyle({ fontWeight: Number(v) })}
              options={[{ value: "400", label: "Regular" }, { value: "500", label: "Medium" }, { value: "600", label: "Semibold" }, { value: "700", label: "Bold" }, { value: "800", label: "Extra bold" }, { value: "900", label: "Black" }] as { value: "400"; label: string }[]} /></Field>
          </div>
          <div className="flex items-center gap-1">
            {(["left", "center", "right"] as const).map((a) => (
              <Button key={a} size="icon-sm" variant="ghost" className={cn(st.align === a && "bg-raised text-fg")} onClick={() => setStyle({ align: a })}>
                {a === "left" ? <AlignLeft /> : a === "center" ? <AlignCenter /> : <AlignRight />}
              </Button>
            ))}
            <div className="mx-1 h-4 w-px bg-border" />
            <Button size="icon-sm" variant="ghost" className={cn(st.fontWeight >= 700 && "bg-raised text-fg")} onClick={() => setStyle({ fontWeight: st.fontWeight >= 700 ? 400 : 700 })}><Bold /></Button>
            <Button size="icon-sm" variant="ghost" className={cn(st.italic && "bg-raised text-fg")} onClick={() => setStyle({ italic: !st.italic })}><Italic /></Button>
            <span className="flex-1" />
            <Color value={st.color} onChange={(v) => setStyle({ color: v }, true)} />
          </div>
          <Row label="Shadow"><Switch checked={st.shadow} onChange={(v) => setStyle({ shadow: v })} /></Row>
          <Row label="Outline"><NumberInput className="w-20" value={st.outlineWidth} min={0} max={20} onChange={(v) => setStyle({ outlineWidth: v }, true)} suffix="px" /><Color value={st.outlineColor} onChange={(v) => setStyle({ outlineColor: v }, true)} /></Row>
          <SectionTitle>Background</SectionTitle>
          <Row label="Color"><Color value={st.bgColor} onChange={(v) => setStyle({ bgColor: v }, true)} /></Row>
          <Row label="Gradient">
            <Switch checked={!!st.bgColor2} onChange={(v) => setStyle({ bgColor2: v ? "#2563eb" : undefined })} />
            {st.bgColor2 && <Color value={st.bgColor2} onChange={(v) => setStyle({ bgColor2: v }, true)} />}
          </Row>
          <Row label="Accent bar"><NumberInput className="w-20" value={st.accentWidth ?? 0} min={0} max={40} onChange={(v) => setStyle({ accentWidth: v }, true)} suffix="px" /><Color value={st.accentColor ?? "#22d3ee"} onChange={(v) => setStyle({ accentColor: v }, true)} /></Row>
          <Row label="Border"><NumberInput className="w-20" value={st.borderWidth ?? 0} min={0} max={20} onChange={(v) => setStyle({ borderWidth: v }, true)} suffix="px" /><Color value={st.borderColor ?? "#ffffff"} onChange={(v) => setStyle({ borderColor: v }, true)} /></Row>
          <Field label="Opacity"><Slider value={st.bgOpacity * 100} min={0} max={100} onChange={(v) => setO({ ...o, style: { ...o.style, bgOpacity: v / 100 } })} onCommit={(v) => setStyle({ bgOpacity: v / 100 })} /></Field>
          <div className="grid grid-cols-2 gap-2">
            <Field label="Corner radius"><NumberInput value={st.bgRadius} min={0} max={200} onChange={(v) => setStyle({ bgRadius: v }, true)} suffix="px" /></Field>
            <Field label="Padding"><NumberInput value={st.padding} min={0} max={200} onChange={(v) => setStyle({ padding: v }, true)} suffix="px" /></Field>
          </div>
        </section>
      ) : o.kind === "video" ? (
        <VideoClipSection o={o} change={change} />
      ) : (
        <section className="space-y-3">
          <SectionTitle>Image</SectionTitle>
          <div className="break-all text-[11px] text-muted">{o.imagePath}</div>
          <Button size="sm" onClick={async () => {
            const p = await pickImage();
            if (!p) return;
            await api.allowImage(p);
            change({ ...o, imagePath: p, name: p.split("/").pop() ?? o.name });
          }}><ImagePlus /> Replace image…</Button>
          <Field label="Fit"><Segmented value={img.fit ?? "contain"} options={[{ value: "contain", label: "Contain" }, { value: "cover", label: "Fill box" }]} onChange={(v) => change({ ...o, style: { ...o.style, fit: v } })} /></Field>
          <div className="grid grid-cols-2 gap-2">
            <Field label="Corner radius"><NumberInput value={img.radius ?? 0} min={0} max={400} onChange={(v) => change({ ...o, style: { ...o.style, radius: v } }, true)} suffix="px" /></Field>
            <Field label="Border"><NumberInput value={img.borderWidth ?? 0} min={0} max={40} onChange={(v) => change({ ...o, style: { ...o.style, borderWidth: v } }, true)} suffix="px" /></Field>
          </div>
          <Row label="Border color"><Color value={img.borderColor ?? "#ffffff"} onChange={(v) => change({ ...o, style: { ...o.style, borderColor: v } }, true)} /></Row>
        </section>
      )}

      <section className="space-y-3">
        <SectionTitle>Timing</SectionTitle>
        <div className="grid grid-cols-2 gap-2">
          <Field label="Start"><TimeInput us={o.startUs} fps={fps} onCommit={(v) => change(o.kind === "video" ? trimClip(o, "start", v, total) : { ...o, startUs: Math.min(v, o.endUs - 200_000) })} /></Field>
          <Field label="Duration"><TimeInput us={dur} fps={fps} onCommit={(v) => change(o.kind === "video" ? trimClip(o, "end", o.startUs + v, total) : { ...o, endUs: Math.min(total, o.startUs + Math.max(200_000, v)) })} /></Field>
        </div>
        <Button size="sm" variant="ghost" onClick={() => {
          const t = useEditor.getState().playheadUs;
          change({ ...o, startUs: Math.min(t, Math.max(0, total - dur)), endUs: Math.min(total, Math.min(t, Math.max(0, total - dur)) + dur) });
        }}>Move to playhead</Button>
      </section>

      <section className="space-y-3">
        <SectionTitle>Animation</SectionTitle>
        <Field label="In"><Segmented value={o.animIn.kind} options={ANIM_OPTIONS} onChange={(k) => anim("animIn", k)} /></Field>
        {o.animIn.kind !== "none" && <CommitSlider value={o.animIn.durationUs / 1000} min={100} max={Math.max(100, Math.min(2000, dur / 2000))} onCommit={(v) => anim("animIn", o.animIn.kind, v * 1000)} />}
        <Field label="Out"><Segmented value={o.animOut.kind} options={ANIM_OPTIONS} onChange={(k) => anim("animOut", k)} /></Field>
        {o.animOut.kind !== "none" && <CommitSlider value={o.animOut.durationUs / 1000} min={100} max={Math.max(100, Math.min(2000, dur / 2000))} onCommit={(v) => anim("animOut", o.animOut.kind, v * 1000)} />}
      </section>

      <section className="space-y-3">
        <SectionTitle>Position & opacity</SectionTitle>
        <div className="grid grid-cols-2 gap-2">
          <Field label="X %"><NumberInput value={Math.round(o.x * 1000) / 10} step={0.5} onChange={(v) => change({ ...o, x: v / 100 }, true)} /></Field>
          <Field label="Y %"><NumberInput value={Math.round(o.y * 1000) / 10} step={0.5} onChange={(v) => change({ ...o, y: v / 100 }, true)} /></Field>
          <Field label="Width %"><NumberInput value={Math.round(o.w * 1000) / 10} min={3} max={150} step={0.5} onChange={(v) => change({ ...o, w: v / 100 }, true)} /></Field>
          <Field label="Height %"><NumberInput value={Math.round(o.h * 1000) / 10} min={2} max={150} step={0.5} onChange={(v) => change({ ...o, h: v / 100 }, true)} /></Field>
        </div>
        <div className="flex gap-1.5">
          <Button size="sm" variant="ghost" onClick={() => change({ ...o, x: (1 - o.w) / 2 })}>Center horizontally</Button>
          <Button size="sm" variant="ghost" onClick={() => change({ ...o, y: (1 - o.h) / 2 })}>Center vertically</Button>
        </div>
        <Field label="Opacity"><CommitSlider value={o.opacity * 100} min={0} max={100} step={1} format={(v) => `${Math.round(v)}%`} onCommit={(v) => change({ ...o, opacity: v / 100 })} /></Field>
      </section>
    </div>
  );
}

/** File, audio and framing of a video clip (the file is only read). */
function VideoClipSection({ o, change }: { o: Overlay; change: (next: Overlay, debounce?: boolean) => void }) {
  const c = o.clip;
  const fps = useFps();
  if (!c) return null;
  const f = frameSize();
  // Keep the clip's picture aspect (box aspect in pixels) when reframing.
  const aspect = (o.w * f.w) / (o.h * f.h);
  const fit = (scale: number, pip: boolean) => {
    let w = scale, h = (w * f.w) / (aspect * f.h);
    if (h > scale) { h = scale; w = (h * aspect * f.h) / f.w; }
    change({ ...o, w, h, x: pip ? 1 - w - 0.03 : (1 - w) / 2, y: pip ? 1 - h - 0.05 : (1 - h) / 2 });
  };
  return (
    <section className="space-y-3">
      <SectionTitle>Clip</SectionTitle>
      <div className="break-all text-[11px] text-muted">{c.path}</div>
      <Row label="Starts in file at"><span className="font-mono text-[11px] tabular-nums text-fg">{timecode(c.sourceInUs, fps)}</span></Row>
      <div className="flex gap-1.5">
        <Button size="sm" variant="ghost" onClick={() => fit(1, false)}>Full frame (B-roll)</Button>
        <Button size="sm" variant="ghost" onClick={() => fit(0.36, true)}>Picture-in-picture</Button>
      </div>
      {c.hasAudio ? (
        <Field label="Clip audio" hint="Muted by default so it never covers your voice. Mixed under the lecture in the export.">
          <CommitSlider value={c.volume * 100} min={0} max={200} step={1} format={(v) => (v === 0 ? "Muted" : `${Math.round(v)}%`)}
            onCommit={(v) => change({ ...o, clip: { ...c, volume: v / 100 } })} />
        </Field>
      ) : <div className="text-[11px] text-faint">This clip has no audio.</div>}
    </section>
  );
}

