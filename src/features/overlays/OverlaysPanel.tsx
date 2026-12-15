import { ArrowUpRight, Captions, Clapperboard, Eye, EyeOff, Image as ImageIcon, Lock, Shapes, Type } from "lucide-react";
import { Button } from "@/components/ui/button";
import { SectionTitle } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { beginDrag } from "@/lib/dnd";
import { DEFAULT_TEXT_STYLE } from "@/lib/raster";
import { MODERN_TEMPLATES, TEXT_TEMPLATES, type TextTemplate } from "@/lib/templates";
import { cn, duration } from "@/lib/utils";
import { useEditor } from "@/stores/editor";
import { createFromPayload, pickImage } from "./create";

function TemplateCard({ t }: { t: TextTemplate }) {
  const st = { ...DEFAULT_TEXT_STYLE, ...t.style };
  const a = (c: string) => `${c}${Math.round(st.bgOpacity * 255).toString(16).padStart(2, "0")}`;
  const bg = st.bgOpacity <= 0 ? "transparent" : st.bgColor2 ? `linear-gradient(135deg, ${a(st.bgColor)}, ${a(st.bgColor2)})` : a(st.bgColor);
  const accent = st.bgOpacity > 0 && (st.accentWidth ?? 0) > 0 ? `inset ${Math.max(2, (st.accentWidth ?? 0) / 4)}px 0 0 ${st.accentColor ?? "#22d3ee"}` : undefined;
  const border = (st.borderWidth ?? 0) > 0 ? `0 0 0 1px ${st.borderColor ?? "#fff"}88` : undefined;
  return (
    <button
      onPointerDown={(e) => beginDrag(e, { kind: "textTemplate", templateId: t.id, label: t.name })}
      onClick={() => void createFromPayload({ kind: "textTemplate", templateId: t.id, label: t.name }, useEditor.getState().playheadUs)}
      className="group flex flex-col overflow-hidden rounded-md border border-border bg-raised/40 text-left transition-colors hover:border-overlay/70"
      title="Click to add at the playhead, or drag onto the preview / timeline">
      <div className="relative aspect-video w-full bg-gradient-to-br from-raised to-panel-2">
      <div className="pointer-events-none absolute" style={{ left: `${t.box.x * 100}%`, top: `${t.box.y * 100}%`, width: `${t.box.w * 100}%`, height: `${t.box.h * 100}%` }}>
        <div className={cn("flex size-full items-center overflow-hidden whitespace-nowrap [&]:block [&]:truncate [&]:leading-[inherit]", `tpl-anim-${t.animIn.kind}`)}
          style={{
            background: bg, boxShadow: [accent, border].filter(Boolean).join(", ") || undefined, textTransform: st.uppercase ? "uppercase" : undefined, fontFamily: st.fontFamily, borderRadius: st.bgRadius / 8, color: st.color, fontWeight: st.fontWeight, fontSize: Math.max(6, st.fontSize / 8), textOverflow: "ellipsis",
            justifyContent: st.align === "left" ? "flex-start" : st.align === "right" ? "flex-end" : "center", padding: `0 ${st.padding / 10}px`,
            WebkitTextStroke: st.outlineWidth ? `${st.outlineWidth / 6}px ${st.outlineColor}` : undefined, textShadow: st.shadow ? "0 1px 3px rgba(0,0,0,.6)" : undefined,
          }}>{t.text}</div>
      </div>
      </div>
      <div className="px-2 py-1.5">
        <div className="text-[11px] font-medium text-fg">{t.name}</div>
        <div className="text-[10px] text-muted">{t.description}</div>
      </div>
    </button>
  );
}

const LATER = [
  { icon: <Shapes className="size-4" />, name: "Shapes & highlights" },
  { icon: <ArrowUpRight className="size-4" />, name: "Arrows & pointers" },
  { icon: <Captions className="size-4" />, name: "Auto captions" },
  { icon: <Clapperboard className="size-4" />, name: "Intro / outro cards" },
];

export function OverlaysPanel() {
  const overlays = useEditor((s) => s.snapshot?.timeline.overlays ?? []);
  const selection = useEditor((s) => s.selection);
  const setSelection = useEditor((s) => s.setSelection);
  const setPlayhead = useEditor((s) => s.setPlayhead);

  return (
    <div className="space-y-5 p-3">
      <section>
        <SectionTitle>Modern · animated</SectionTitle>
        <p className="mb-2 text-[11px] text-faint">Nothing is added automatically. Click to place at the playhead, or drag onto the preview or the timeline. Hover a card to see its animation.</p>
        <div className="grid grid-cols-2 gap-2">{MODERN_TEMPLATES.map((t) => <TemplateCard key={t.id} t={t} />)}</div>
      </section>

      <section>
        <SectionTitle>Classic</SectionTitle>
        <div className="grid grid-cols-2 gap-2">{TEXT_TEMPLATES.map((t) => <TemplateCard key={t.id} t={t} />)}</div>
      </section>

      <section>
        <SectionTitle>Image</SectionTitle>
        <Button className="w-full" onClick={async () => {
          const p = await pickImage();
          if (p) await createFromPayload({ kind: "image", path: p, label: p.split("/").pop() ?? "Image" }, useEditor.getState().playheadUs);
        }}><ImageIcon /> Add image or logo…</Button>
        <p className="mt-1.5 text-[11px] text-faint">PNG with transparency works best. The file is referenced, never modified.</p>
      </section>

      {overlays.length > 0 && (
        <section>
          <SectionTitle>In this lecture ({overlays.length})</SectionTitle>
          <div className="space-y-1">
            {[...overlays].sort((a, b) => a.startUs - b.startUs).map((o) => (
              <button key={o.id} onClick={() => { setSelection({ type: "overlay", id: o.id }); setPlayhead(o.startUs); }}
                className={cn("flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs hover:bg-hover", selection?.type === "overlay" && selection.id === o.id && "bg-overlay/15 text-fg")}>
                {o.kind === "text" ? <Type className="size-3.5 text-overlay" /> : <ImageIcon className="size-3.5 text-overlay" />}
                <span className="min-w-0 flex-1 truncate">{o.kind === "text" ? o.text : o.name}</span>
                <span className="text-[10px] text-faint tabular-nums">{duration(o.startUs)}</span>
                {o.opacity > 0 ? <Eye className="size-3 text-faint" /> : <EyeOff className="size-3 text-faint" />}
              </button>
            ))}
          </div>
        </section>
      )}

      <section>
        <SectionTitle>Coming in later builds</SectionTitle>
        <div className="grid grid-cols-2 gap-2">
          {LATER.map((l) => (
            <Tip key={l.name} content="Available in a later build">
              <div className="flex cursor-not-allowed items-center gap-2 rounded-md border border-border px-2 py-2 text-[11px] text-faint opacity-60">
                {l.icon}<span className="flex-1">{l.name}</span><Lock className="size-3" />
              </div>
            </Tip>
          ))}
        </div>
      </section>
    </div>
  );
}
