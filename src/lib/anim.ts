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
/** compile.rs ZOOM_FROM: zoom animations scale from/to this size. */
export const ZOOM_FROM = 0.85;
/** compile.rs POP_FROM: pop animations scale from/to this size (springy on the way in). */
export const POP_FROM = 0.5;
/** Ease-out-back: overshoots ~10 % then settles (compile.rs back_in_expr). */
export const easeOutBack = (p: number) => { const q = clip01(p) - 1; return 1 + 2.70158 * q * q * q + 1.70158 * q * q; };
/** compile.rs BLUR_SIGMA_1080: gblur sigma at a 1080-px-high frame. */
export const BLUR_SIGMA_1080 = 14;

export interface OverlayFrame {
  visible: boolean;
  alpha: number;
  /** Offset in output pixels at the given frame size. */
  dx: number;
  dy: number;
  /** Size multiplier around the box centre (zoom animation). */
  scale: number;
  /** Alpha of the blurred copy drawn under the sharp one (blur animation). */
  blurAlpha: number;
}

export function overlayFrame(o: Overlay, tUs: number, frameW: number, frameH: number): OverlayFrame {
  const end = o.endUs;
  if (tUs < o.startUs || tUs > end) return { visible: false, alpha: 0, dx: 0, dy: 0, scale: 1, blurAlpha: 0 };
  let alpha = o.opacity;
  let dx = 0;
  let dy = 0;
  let scale = 1;
  let blurAlpha = 0;
  const din = o.animIn.durationUs;
  const dout = o.animOut.durationUs;
  if (o.animIn.kind !== "none" && din > 0) {
    // ffmpeg fade alpha=1 is linear.
    alpha *= clip01((tUs - o.startUs) / din);
    const e = easeOutCubic((tUs - o.startUs) / din);
    if (o.animIn.kind === "slideUp") dy += (1 - e) * Math.round(frameH * SLIDE_FRACTION);
    if (o.animIn.kind === "slideLeft") dx += (1 - e) * Math.round(frameW * SLIDE_FRACTION);
    if (o.animIn.kind === "slideDown") dy -= (1 - e) * Math.round(frameH * SLIDE_FRACTION);
    if (o.animIn.kind === "slideRight") dx -= (1 - e) * Math.round(frameW * SLIDE_FRACTION);
    if (o.animIn.kind === "zoom") scale *= ZOOM_FROM + (1 - ZOOM_FROM) * e;
    if (o.animIn.kind === "pop") scale *= POP_FROM + (1 - POP_FROM) * easeOutBack((tUs - o.startUs) / din);
    if (o.animIn.kind === "blur" && tUs <= o.startUs + din) blurAlpha += o.opacity * (1 - clip01((tUs - o.startUs) / din));
  }
  if (o.animOut.kind !== "none" && dout > 0) {
    const outStart = end - dout;
    alpha *= 1 - clip01((tUs - outStart) / dout);
    const e = easeInCubic((tUs - outStart) / dout);
    if (o.animOut.kind === "slideUp") dy -= e * Math.round(frameH * SLIDE_FRACTION);
    if (o.animOut.kind === "slideLeft") dx -= e * Math.round(frameW * SLIDE_FRACTION);
    if (o.animOut.kind === "slideDown") dy += e * Math.round(frameH * SLIDE_FRACTION);
    if (o.animOut.kind === "slideRight") dx += e * Math.round(frameW * SLIDE_FRACTION);
    if (o.animOut.kind === "zoom") scale *= 1 - (1 - ZOOM_FROM) * e;
    if (o.animOut.kind === "pop") scale *= 1 - (1 - POP_FROM) * e;
    if (o.animOut.kind === "blur" && tUs >= outStart) blurAlpha += o.opacity * clip01((tUs - outStart) / dout);
  }
  return { visible: true, alpha, dx, dy, scale, blurAlpha: clip01(blurAlpha) };
}
