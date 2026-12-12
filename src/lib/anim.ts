/**
 * Overlay animation curves. These MUST stay identical to the ffmpeg expressions
 * in src-tauri/src/render/compile.rs (overlay_position + alpha fades) so preview
 * and export match (UI_DESIGN §10).
 */
import type { Overlay } from "@/ipc/types";

const clip01 = (v: number) => Math.min(1, Math.max(0, v));
export const easeOutCubic = (p: number) => 1 - Math.pow(1 - clip01(p), 3);
export const easeInCubic = (p: number) => Math.pow(clip01(p), 3);

export const SLIDE_FRACTION = 0.05;

export interface OverlayFrame {
  visible: boolean;
  alpha: number;
  /** Offset in output pixels at the given frame size. */
  dx: number;
  dy: number;
}

export function overlayFrame(o: Overlay, tUs: number, frameW: number, frameH: number): OverlayFrame {
  const end = o.endUs;
  if (tUs < o.startUs || tUs > end) return { visible: false, alpha: 0, dx: 0, dy: 0 };
  let alpha = o.opacity;
  let dx = 0;
  let dy = 0;
  const din = o.animIn.durationUs;
  const dout = o.animOut.durationUs;
  if (o.animIn.kind !== "none" && din > 0) {
    // ffmpeg fade alpha=1 is linear.
    alpha *= clip01((tUs - o.startUs) / din);
    const e = easeOutCubic((tUs - o.startUs) / din);
    if (o.animIn.kind === "slideUp") dy += (1 - e) * Math.round(frameH * SLIDE_FRACTION);
    if (o.animIn.kind === "slideLeft") dx += (1 - e) * Math.round(frameW * SLIDE_FRACTION);
  }
  if (o.animOut.kind !== "none" && dout > 0) {
    const outStart = end - dout;
    alpha *= 1 - clip01((tUs - outStart) / dout);
    const e = easeInCubic((tUs - outStart) / dout);
    if (o.animOut.kind === "slideUp") dy -= e * Math.round(frameH * SLIDE_FRACTION);
    if (o.animOut.kind === "slideLeft") dx -= e * Math.round(frameW * SLIDE_FRACTION);
  }
  return { visible: true, alpha, dx, dy };
}
