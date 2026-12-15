/**
 * Overlay rasterizer. Text and image overlays are drawn into a PNG at OUTPUT
 * resolution; the same PNG is shown in preview and composited by ffmpeg, so the
 * two cannot drift (UI_DESIGN §10 parity rule).
 */
import type { Overlay, TextStyle } from "@/ipc/types";

export const FONT_STACKS: { value: string; label: string }[] = [
  { value: "Inter, 'Kohinoor Devanagari', 'Noto Sans Devanagari', system-ui, sans-serif", label: "Inter / Devanagari" },
  { value: "'SF Pro Display', -apple-system, 'Kohinoor Devanagari', system-ui, sans-serif", label: "System (SF Pro)" },
  { value: "'Helvetica Neue', Helvetica, 'Devanagari Sangam MN', Arial, sans-serif", label: "Helvetica" },
  { value: "Georgia, 'Devanagari MT', 'Times New Roman', serif", label: "Georgia (serif)" },
  { value: "'JetBrains Mono', 'SF Mono', Menlo, Monaco, monospace", label: "Monospace (code)" },
];

export const DEFAULT_TEXT_STYLE: TextStyle = {
  fontFamily: FONT_STACKS[0].value,
  fontWeight: 700,
  fontSize: 64,
  color: "#ffffff",
  align: "center",
  bgColor: "#000000",
  bgOpacity: 0,
  bgRadius: 16,
  padding: 24,
  shadow: true,
  outlineColor: "#000000",
  outlineWidth: 0,
  italic: false,
  lineHeight: 1.2,
};

export function textStyleOf(o: Overlay): TextStyle {
  return { ...DEFAULT_TEXT_STYLE, ...(o.style as Partial<TextStyle>) };
}

function roundRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  const rr = Math.max(0, Math.min(r, w / 2, h / 2));
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.arcTo(x + w, y, x + w, y + h, rr);
  ctx.arcTo(x + w, y + h, x, y + h, rr);
  ctx.arcTo(x, y + h, x, y, rr);
  ctx.arcTo(x, y, x + w, y, rr);
  ctx.closePath();
}

function hexA(hex: string, a: number) {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return `rgba(0,0,0,${a})`;
  const n = parseInt(m[1], 16);
  return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${a})`;
}

function wrap(ctx: CanvasRenderingContext2D, text: string, maxW: number): string[] {
  const out: string[] = [];
  for (const para of text.split("\n")) {
    const words = para.split(/(\s+)/);
    let line = "";
    for (const w of words) {
      const test = line + w;
      if (ctx.measureText(test).width > maxW && line.trim()) {
        out.push(line.trimEnd());
        line = w.trimStart();
      } else line = test;
    }
    out.push(line.trimEnd());
  }
  return out;
}

export interface RasterResult {
  dataUrl: string;
  base64: string;
  /** Height (normalized) the text needs; callers may grow the box to it. */
  neededH: number;
}

/** Rasterizes a text overlay at output resolution. */
export async function rasterizeText(o: Overlay, frameW: number, frameH: number): Promise<RasterResult> {
  const st = textStyleOf(o);
  const scale = frameH / 1080;
  const w = Math.max(2, Math.round(o.w * frameW));
  const fontPx = st.fontSize * scale;
  const pad = st.padding * scale;
  const font = `${st.italic ? "italic " : ""}${st.fontWeight} ${fontPx}px ${st.fontFamily}`;
  try {
    await document.fonts.load(font, o.text ?? "");
  } catch {
    /* system fonts */
  }
  const measure = document.createElement("canvas").getContext("2d")!;
  measure.font = font;
  const text = st.uppercase ? (o.text ?? "").toUpperCase() : o.text ?? "";
  const accentPad = (st.bgOpacity > 0 ? st.accentWidth ?? 0 : 0) * scale;
  const lines = wrap(measure, text, Math.max(10, w - pad * 2 - accentPad));
  const lineH = fontPx * st.lineHeight;
  const contentH = lines.length * lineH + pad * 2;
  const h = Math.max(2, Math.round(Math.max(o.h * frameH, contentH)));

  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const ctx = c.getContext("2d")!;
  const radius = st.bgRadius * scale;
  if (st.bgOpacity > 0) {
    if (st.bgColor2) {
      const g = ctx.createLinearGradient(0, 0, w, h);
      g.addColorStop(0, hexA(st.bgColor, st.bgOpacity));
      g.addColorStop(1, hexA(st.bgColor2, st.bgOpacity));
      ctx.fillStyle = g;
    } else ctx.fillStyle = hexA(st.bgColor, st.bgOpacity);
    roundRect(ctx, 0, 0, w, h, radius);
    ctx.fill();
    if ((st.accentWidth ?? 0) > 0) {
      // Accent bar clipped to the rounded box.
      ctx.save();
      roundRect(ctx, 0, 0, w, h, radius);
      ctx.clip();
      ctx.fillStyle = st.accentColor ?? "#22d3ee";
      ctx.fillRect(0, 0, (st.accentWidth ?? 0) * scale, h);
      ctx.restore();
    }
    if ((st.borderWidth ?? 0) > 0) {
      const bw = (st.borderWidth ?? 0) * scale;
      ctx.lineWidth = bw;
      ctx.strokeStyle = st.borderColor ?? "rgba(255,255,255,0.35)";
      roundRect(ctx, bw / 2, bw / 2, w - bw, h - bw, Math.max(0, radius - bw / 2));
      ctx.stroke();
    }
  }
  ctx.font = font;
  ctx.textBaseline = "middle";
  ctx.textAlign = st.align;
  const x = st.align === "left" ? pad + accentPad : st.align === "right" ? w - pad : (w + accentPad) / 2;
  const top = (h - lines.length * lineH) / 2;
  lines.forEach((ln, i) => {
    const y = top + lineH * (i + 0.5);
    if (st.shadow) {
      ctx.shadowColor = "rgba(0,0,0,0.55)";
      ctx.shadowBlur = 12 * scale;
      ctx.shadowOffsetY = 3 * scale;
    }
    if (st.outlineWidth > 0) {
      ctx.lineJoin = "round";
      ctx.lineWidth = st.outlineWidth * scale * 2;
      ctx.strokeStyle = st.outlineColor;
      ctx.strokeText(ln, x, y);
      ctx.shadowColor = "transparent";
    }
    ctx.fillStyle = st.color;
    ctx.fillText(ln, x, y);
    ctx.shadowColor = "transparent";
  });
  const dataUrl = c.toDataURL("image/png");
  return { dataUrl, base64: dataUrl.slice(dataUrl.indexOf(",") + 1), neededH: contentH / frameH };
}

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((res, rej) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => res(img);
    img.onerror = () => rej(new Error("Could not load the image"));
    img.src = src;
  });
}

/** Rasterizes an image overlay (fit, rounded corners, border) at output resolution. */
export async function rasterizeImage(o: Overlay, src: string, frameW: number, frameH: number): Promise<RasterResult> {
  const st = o.style as { radius?: number; borderColor?: string; borderWidth?: number; fit?: "contain" | "cover" };
  const scale = frameH / 1080;
  const img = await loadImage(src);
  const w = Math.max(2, Math.round(o.w * frameW));
  const h = Math.max(2, Math.round(o.h * frameH));
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const ctx = c.getContext("2d")!;
  const r = (st.radius ?? 0) * scale;
  const fit = st.fit ?? "contain";
  const ir = img.naturalWidth / img.naturalHeight;
  let dw = w, dh = h;
  if ((fit === "contain") === ir > w / h) dh = w / ir;
  else dw = h * ir;
  const dx = (w - dw) / 2, dy = (h - dh) / 2;
  const bx = fit === "cover" ? 0 : dx, by = fit === "cover" ? 0 : dy;
  const bw = fit === "cover" ? w : dw, bh = fit === "cover" ? h : dh;
  ctx.save();
  roundRect(ctx, bx, by, bw, bh, r);
  ctx.clip();
  ctx.drawImage(img, dx, dy, dw, dh);
  ctx.restore();
  const bwid = (st.borderWidth ?? 0) * scale;
  if (bwid > 0) {
    ctx.lineWidth = bwid;
    ctx.strokeStyle = st.borderColor ?? "#ffffff";
    roundRect(ctx, bx + bwid / 2, by + bwid / 2, bw - bwid, bh - bwid, Math.max(0, r - bwid / 2));
    ctx.stroke();
  }
  const dataUrl = c.toDataURL("image/png");
  return { dataUrl, base64: dataUrl.slice(dataUrl.indexOf(",") + 1), neededH: o.h };
}

export async function imageAspect(src: string): Promise<number> {
  const img = await loadImage(src);
  return img.naturalWidth / img.naturalHeight;
}
