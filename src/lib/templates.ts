import type { Overlay, TextStyle } from "@/ipc/types";
import { DEFAULT_TEXT_STYLE } from "./raster";

export interface TextTemplate {
  id: string;
  name: string;
  description: string;
  text: string;
  box: { x: number; y: number; w: number; h: number };
  durationUs: number;
  style: Partial<TextStyle>;
  animIn: Overlay["animIn"];
  animOut: Overlay["animOut"];
}

const anim = (kind: Overlay["animIn"]["kind"], ms: number) => ({ kind, durationUs: ms * 1000 });
const fade = (ms: number) => anim("fade", ms);
/** Default overlay animation length: quick, so overlays never feel sluggish. */
export const DEFAULT_ANIM_US = 250_000;

/** Overlay library (never auto-inserted; the creator drags these in — PRD FR-24). */
export const TEXT_TEMPLATES: TextTemplate[] = [
  {
    id: "title", name: "Title", description: "Large centered title", text: "Lecture Title",
    box: { x: 0.1, y: 0.38, w: 0.8, h: 0.2 }, durationUs: 4_000_000,
    style: { fontSize: 96, fontWeight: 800 }, animIn: anim("zoom", 300), animOut: fade(250),
  },
  {
    id: "lower-third", name: "Lower third", description: "Name / topic strip", text: "Your Name · Topic",
    box: { x: 0.04, y: 0.78, w: 0.42, h: 0.1 }, durationUs: 5_000_000,
    style: { fontSize: 44, fontWeight: 700, align: "left", bgOpacity: 0.72, bgColor: "#111827", bgRadius: 14, padding: 22, shadow: false },
    animIn: anim("slideLeft", 280), animOut: fade(200),
  },
  {
    id: "chapter", name: "Chapter label", description: "Small topic tag, top-left", text: "Part 2 · Bean Scopes",
    box: { x: 0.03, y: 0.04, w: 0.3, h: 0.07 }, durationUs: 4_000_000,
    style: { fontSize: 32, fontWeight: 600, align: "left", bgOpacity: 0.85, bgColor: "#5b8cff", bgRadius: 10, padding: 16, shadow: false },
    animIn: anim("slideUp", 250), animOut: fade(200),
  },
  {
    id: "callout", name: "Callout", description: "Highlight note", text: "Important: singleton is the default scope",
    box: { x: 0.25, y: 0.08, w: 0.5, h: 0.1 }, durationUs: 5_000_000,
    style: { fontSize: 40, fontWeight: 700, bgOpacity: 0.9, bgColor: "#f59e0b", color: "#111111", bgRadius: 12, padding: 18, shadow: false },
    animIn: anim("zoom", 250), animOut: fade(200),
  },
  {
    id: "caption", name: "Caption", description: "Subtitle-style line", text: "यहाँ से कोड शुरू करते हैं",
    box: { x: 0.15, y: 0.86, w: 0.7, h: 0.08 }, durationUs: 3_000_000,
    style: { fontSize: 42, fontWeight: 600, bgOpacity: 0.6, bgColor: "#000000", bgRadius: 8, padding: 14, shadow: false },
    animIn: fade(150), animOut: fade(150),
  },
  {
    id: "outline", name: "Bold outline", description: "Outlined headline", text: "Let's code!",
    box: { x: 0.2, y: 0.4, w: 0.6, h: 0.16 }, durationUs: 3_000_000,
    style: { fontSize: 88, fontWeight: 900, outlineWidth: 4, outlineColor: "#111111", color: "#ffd84d", shadow: true },
    animIn: anim("blur", 300), animOut: anim("blur", 250),
  },
];

/** Modern animated templates: gradients, accent bars, glass and pop/slide motion. */
export const MODERN_TEMPLATES: TextTemplate[] = [
  {
    id: "gradient-lower-third", name: "Gradient lower third", description: "Name strip with accent bar", text: "Your Name · Spring Boot",
    box: { x: 0.04, y: 0.79, w: 0.4, h: 0.1 }, durationUs: 5_000_000,
    style: { fontSize: 42, fontWeight: 700, align: "left", bgOpacity: 0.95, bgColor: "#6d28d9", bgColor2: "#2563eb", bgRadius: 14, padding: 22, shadow: false, accentWidth: 10, accentColor: "#22d3ee" },
    animIn: anim("slideRight", 350), animOut: anim("slideLeft", 250),
  },
  {
    id: "glass-title", name: "Glass title", description: "Frosted card, springy pop", text: "Bean Scopes Explained",
    box: { x: 0.18, y: 0.38, w: 0.64, h: 0.18 }, durationUs: 4_000_000,
    style: { fontSize: 84, fontWeight: 800, bgOpacity: 0.18, bgColor: "#ffffff", bgRadius: 28, padding: 30, shadow: true, borderWidth: 2, borderColor: "#ffffff" },
    animIn: anim("pop", 450), animOut: anim("zoom", 250),
  },
  {
    id: "topic-pill", name: "Topic pill", description: "Rounded gradient tag", text: "NEW TOPIC",
    box: { x: 0.04, y: 0.05, w: 0.2, h: 0.07 }, durationUs: 3_500_000,
    style: { fontSize: 30, fontWeight: 800, bgOpacity: 1, bgColor: "#f43f5e", bgColor2: "#f97316", bgRadius: 60, padding: 14, shadow: false, uppercase: true },
    animIn: anim("pop", 400), animOut: fade(200),
  },
  {
    id: "code-tip", name: "Code tip", description: "Dark note with green bar", text: "Tip: @Scope(\"prototype\") creates a new bean each time",
    box: { x: 0.52, y: 0.06, w: 0.44, h: 0.1 }, durationUs: 5_000_000,
    style: { fontFamily: "'JetBrains Mono', 'SF Mono', Menlo, Monaco, monospace", fontSize: 32, fontWeight: 600, align: "left", bgOpacity: 0.92, bgColor: "#0f172a", bgRadius: 12, padding: 20, shadow: false, accentWidth: 8, accentColor: "#22c55e", color: "#e2e8f0" },
    animIn: anim("slideDown", 300), animOut: fade(200),
  },
  {
    id: "warning-note", name: "Warning note", description: "Amber bar, slides in", text: "Common mistake: forgetting @Component",
    box: { x: 0.28, y: 0.82, w: 0.44, h: 0.09 }, durationUs: 5_000_000,
    style: { fontSize: 36, fontWeight: 700, align: "left", bgOpacity: 0.92, bgColor: "#1f2937", bgRadius: 12, padding: 18, shadow: false, accentWidth: 10, accentColor: "#f59e0b" },
    animIn: anim("slideUp", 300), animOut: fade(200),
  },
  {
    id: "subscribe", name: "Subscribe badge", description: "Red pill, pops in", text: "🔔 Subscribe for more",
    box: { x: 0.74, y: 0.84, w: 0.22, h: 0.08 }, durationUs: 4_000_000,
    style: { fontSize: 34, fontWeight: 800, bgOpacity: 1, bgColor: "#dc2626", bgColor2: "#b91c1c", bgRadius: 60, padding: 16, shadow: false },
    animIn: anim("pop", 450), animOut: anim("pop", 250),
  },
];

/** Every text template (classic + modern), for lookups by id. */
export const ALL_TEMPLATES: TextTemplate[] = [...MODERN_TEMPLATES, ...TEXT_TEMPLATES];

export function textOverlayFromTemplate(t: TextTemplate, id: string, startUs: number, track: number, defaultFont?: string): Overlay {
  return {
    id, kind: "text", name: t.name, track, startUs, endUs: startUs + t.durationUs,
    ...t.box, opacity: 1, animIn: { ...t.animIn }, animOut: { ...t.animOut },
    style: { ...DEFAULT_TEXT_STYLE, ...(defaultFont ? { fontFamily: defaultFont } : {}), ...t.style },
    text: t.text, imagePath: null, rasterPath: null,
  };
}

export function imageOverlay(id: string, path: string, aspect: number, startUs: number, track: number, frameAspect: number): Overlay {
  const w = 0.25;
  const h = Math.min(0.6, (w * frameAspect) / aspect);
  const name = path.split(/[\\/]/).pop() ?? "Image";
  return {
    id, kind: "image", name, track, startUs, endUs: startUs + 5_000_000,
    x: 0.72, y: 0.06, w, h, opacity: 1, animIn: fade(250), animOut: fade(200),
    style: { radius: 12, borderColor: "#ffffff", borderWidth: 0, fit: "contain" },
    text: null, imagePath: path, rasterPath: null,
  };
}
