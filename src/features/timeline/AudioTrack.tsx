import { useEffect, useRef } from "react";
import { useResolvedTheme } from "@/hooks/useResolvedTheme";
import { useEditor } from "@/stores/editor";
import type { Viewport } from "./Timeline";
import { AUDIO_ROW_H, LABEL_W } from "./geometry";

const PEAK_US = 20_000; // one waveform sample per 20 ms (backend contract)

/** Draws the visible part of each part's waveform onto one viewport-sized canvas. */
export function AudioTrack({ pps, vp }: { pps: number; vp: Viewport }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const layout = useEditor((s) => s.snapshot?.layout);
  const waveforms = useEditor((s) => s.waveforms);
  const selection = useEditor((s) => s.selection);

  const left = Math.max(0, vp.left);
  const width = Math.max(1, vp.width - LABEL_W);

  const theme = useResolvedTheme();
  useEffect(() => {
    const c = ref.current;
    if (!c || !layout) return;
    const dpr = window.devicePixelRatio || 1;
    const h = AUDIO_ROW_H - 2;
    c.width = Math.ceil(width * dpr);
    c.height = Math.ceil(h * dpr);
    const ctx = c.getContext("2d")!;
    ctx.scale(dpr, dpr);
    ctx.clearRect(0, 0, width, h);
    const mid = h / 2;
    layout.parts.forEach((p, idx) => {
      const peaks = waveforms[p.assetId];
      const x0 = (p.outStartUs / 1e6) * pps - left;
      const x1 = (p.outEndUs / 1e6) * pps - left;
      const a = Math.max(0, Math.floor(x0)), b = Math.min(width, Math.ceil(x1));
      if (b <= a) return;
      const selected = selection?.type === "part" && selection.id === p.partId;
      ctx.fillStyle = idx % 2 ? "rgba(52,211,153,0.07)" : "rgba(52,211,153,0.04)";
      ctx.fillRect(a, 1, b - a, h - 2);
      if (!peaks) return;
      ctx.fillStyle = selected ? "rgba(110,231,183,0.95)" : "rgba(52,211,153,0.75)";
      for (let px = a; px < b; px++) {
        const sp = p.speed || 1;
        const s0 = p.sourceInUs + ((px - x0) / pps) * 1e6 * sp;
        const s1 = s0 + (1e6 / pps) * sp;
        let i0 = Math.floor(s0 / PEAK_US), i1 = Math.max(i0 + 1, Math.ceil(s1 / PEAK_US));
        i0 = Math.max(0, i0);
        i1 = Math.min(peaks.length, i1);
        let m = 0;
        for (let i = i0; i < i1; i++) if (peaks[i] > m) m = peaks[i];
        const amp = (m / 255) * (mid - 2);
        ctx.fillRect(px, mid - amp, 1, Math.max(1, amp * 2));
      }
    });
    // Lecture audio fades as an envelope line.
    ctx.strokeStyle = getComputedStyle(document.documentElement).getPropertyValue("--color-muted").trim() || "#9aa3ae";
    ctx.lineWidth = 1;
    const env = (from: number, to: number, up: boolean) => {
      const xa = (from / 1e6) * pps - left, xb = (to / 1e6) * pps - left;
      if (xb < 0 || xa > width) return;
      ctx.beginPath();
      ctx.moveTo(xa, up ? h - 2 : 2);
      ctx.lineTo(xb, up ? 2 : h - 2);
      ctx.stroke();
    };
    if (layout.fadeIn.audioUs > 0) env(0, layout.fadeIn.audioUs, true);
    if (layout.fadeOut.audioUs > 0) env(layout.totalUs - layout.fadeOut.audioUs, layout.totalUs, false);
  }, [layout, waveforms, pps, left, width, selection, theme]);

  return <canvas ref={ref} className="pointer-events-none absolute top-px" style={{ left, width, height: AUDIO_ROW_H - 2 }} />;
}
