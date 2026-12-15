/**
 * Pure preview mixing math: which parts are active at an output time and with
 * what opacity/volume. Mirrors render/compile.rs (xfade fade|fadeblack +
 * acrossfade, in-place dips, fade/afade at lecture start/end). zoomin/hblur joins are a
 * visual approximation (scale / CSS blur); timing and audio are exact.
 * Sped-up parts map output→source time through `speed`.
 */
import type { Layout } from "@/ipc/types";

export interface ActivePart {
  index: number;
  sourceUs: number;
  opacity: number; // video alpha for this layer
  volume: number; // 0..1
  scale: number; // CSS scale (zoom join), 1 = none
  blur: number; // blur as a fraction of frame height (blur join), 0 = none
  rate: number; // playbackRate (part speed)
}

export interface Mix {
  layers: ActivePart[]; // bottom → top
  black: number; // alpha of a black layer above the video
}

/** Peak blur of a blur join, fraction of frame height (approximation of xfade hblur). */
export const BLUR_JOIN = 0.02;

const c01 = (v: number) => Math.min(1, Math.max(0, v));

export function mixAt(l: Layout, t: number): Mix {
  const n = l.parts.length;
  if (n === 0) return { layers: [], black: 1 };
  const tt = Math.min(Math.max(0, t), Math.max(0, l.totalUs - 1));
  let idx = -1;
  for (let i = n - 1; i >= 0; i--) {
    if (tt >= l.parts[i].outStartUs && tt < l.parts[i].outEndUs) { idx = i; break; }
  }
  if (idx < 0) idx = tt < l.parts[0].outStartUs ? 0 : n - 1;
  const src = (i: number) => l.parts[i].sourceInUs + Math.round((tt - l.parts[i].outStartUs) * (l.parts[i].speed || 1));
  const layer = (i: number, opacity: number, volume: number, extra: Partial<ActivePart> = {}): ActivePart =>
    ({ index: i, sourceUs: src(i), opacity, volume, scale: 1, blur: 0, rate: l.parts[i].speed || 1, ...extra });
  let layers: ActivePart[] = [layer(idx, 1, 1)];
  let black = 0;

  // In the overlap with the previous part?
  if (idx > 0) {
    const j = l.joins[idx - 1];
    const prev = l.parts[idx - 1];
    if (j && j.effectiveUs > 0 && tt < prev.outEndUs) {
      const prog = c01((tt - j.outStartUs) / j.effectiveUs);
      if (j.kind === "dip") {
        if (prog < 0.5) {
          layers = [layer(idx - 1, 1, 1 - prog), layer(idx, 0, prog)];
          black = prog * 2;
        } else {
          layers = [layer(idx - 1, 0, 1 - prog), layer(idx, 1, prog)];
          black = (1 - prog) * 2;
        }
      } else if (j.kind === "zoom") {
        layers = [layer(idx - 1, 1, 1 - prog, { scale: 1 + prog }), layer(idx, prog, prog)];
      } else if (j.kind === "blur") {
        const b = BLUR_JOIN * (1 - Math.abs(2 * prog - 1));
        layers = [layer(idx - 1, 1, 1 - prog, { blur: b }), layer(idx, prog, prog, { blur: b })];
      } else {
        layers = [layer(idx - 1, 1, 1 - prog), layer(idx, prog, prog)];
      }
    }
  }

  // Transitions that could not overlap (speech on both sides) dip through black
  // in place: linear, half before and half after the cut (compile.rs fade=t=out/in).
  l.joins.forEach((j, k) => {
    if (!(j.flashUs > 0)) return;
    const half = j.flashUs / 2;
    const d = Math.abs(tt - l.parts[k + 1].outStartUs);
    if (d < half) black = Math.max(black, 1 - d / half);
  });

  // Lecture fade in / out.
  const vin = l.fadeIn.videoUs, ain = l.fadeIn.audioUs;
  const vout = l.fadeOut.videoUs, aout = l.fadeOut.audioUs;
  const total = l.totalUs;
  let aGain = 1;
  if (vin > 0 && tt < vin) black = Math.max(black, 1 - tt / vin);
  if (ain > 0 && tt < ain) aGain *= tt / ain;
  if (vout > 0 && tt > total - vout) black = Math.max(black, (tt - (total - vout)) / vout);
  if (aout > 0 && tt > total - aout) aGain *= c01((total - tt) / aout);
  // Join smoothing envelopes over non-speech padding (linear, same as afade in compile.rs).
  layers.forEach((x) => {
    const pl = l.parts[x.index];
    let g = aGain;
    const local = x.sourceUs - pl.sourceInUs;
    const remain = pl.sourceOutUs - x.sourceUs;
    if (pl.audioLeadFadeUs > 0 && local < pl.audioLeadFadeUs) g *= c01(local / pl.audioLeadFadeUs);
    if (pl.audioTailFadeUs > 0 && remain < pl.audioTailFadeUs) g *= c01(remain / pl.audioTailFadeUs);
    x.volume = c01(x.volume * g);
  });
  return { layers, black: c01(black) };
}

/** Output time of a source time inside a laid-out part (speed-aware). */
export const sourceToOutput = (p: Layout["parts"][number], srcUs: number) => p.outStartUs + (srcUs - p.sourceInUs) / (p.speed || 1);
/** Source time of an output time inside a laid-out part (speed-aware). */
export const outputToSource = (p: Layout["parts"][number], outUs: number) => p.sourceInUs + (outUs - p.outStartUs) * (p.speed || 1);

/** Index of the next part whose start is within `lookaheadUs` of t (for preloading). */
export function upcoming(l: Layout, t: number, lookaheadUs: number): number | null {
  for (let i = 0; i < l.parts.length; i++) {
    const s = l.parts[i].outStartUs;
    if (s > t && s - t <= lookaheadUs) return i;
  }
  return null;
}
