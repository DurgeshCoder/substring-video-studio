export const LABEL_W = 112;
export const RULER_H = 28;
export const OVERLAY_ROW_H = 30;
export const VIDEO_ROW_H = 72;
export const AUDIO_ROW_H = 48;
export const SNAP_PX = 8;

const STEPS = [0.1, 0.2, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800];

/** Ruler major-tick step (seconds) giving at least ~90 px between labels. */
export function tickStep(pxPerSec: number): number {
  return STEPS.find((s) => s * pxPerSec >= 90) ?? 3600;
}

export function fmtRuler(sec: number, step: number): string {
  const m = Math.floor(sec / 60);
  const s = sec - m * 60;
  if (step < 1) return `${m}:${s.toFixed(1).padStart(4, "0")}`;
  const h = Math.floor(m / 60);
  const ss = String(Math.round(s)).padStart(2, "0");
  return h > 0 ? `${h}:${String(m % 60).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

/** Snaps `us` to the nearest target within SNAP_PX at this zoom. */
export function snapUs(us: number, targets: number[], pxPerSec: number, enabled: boolean): { us: number; snapped: number | null } {
  if (!enabled) return { us, snapped: null };
  const tol = (SNAP_PX / pxPerSec) * 1e6;
  let best: number | null = null;
  for (const t of targets) if (Math.abs(t - us) <= tol && (best === null || Math.abs(t - us) < Math.abs(best - us))) best = t;
  return best === null ? { us, snapped: null } : { us: best, snapped: best };
}
