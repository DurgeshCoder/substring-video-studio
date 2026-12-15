/**
 * Preview playback clock. Wall clock is the master; the visible video only
 * steers it while it is really playing. A buffering video may hold the clock
 * briefly (so a cut does not skip frames), but never for long — a video that
 * has ended or cannot load must not freeze playback.
 */

/** Longest the clock waits for a buffering video before moving on (wall time). */
export const MAX_STALL_US = 400_000;
/** Follow the video's own time when it is this close to the clock. */
export const FOLLOW_US = 250_000;

export interface MainVideo {
  /** Output time the video is showing, when it is playing normally; else null. */
  fromVideoUs: number | null;
  /** Seeking or still loading data for the current position (not ended). */
  buffering: boolean;
}

export interface ClockState { t: number; stalledUs: number }

/**
 * One tick: `dtWallUs` real time passed, `rate` the preview speed.
 * Returns the new output time and how long the clock has been held.
 */
export function stepClock(s: ClockState, dtWallUs: number, rate: number, main: MainVideo | null): ClockState {
  const advanced = s.t + dtWallUs * rate;
  if (main?.fromVideoUs != null && Math.abs(main.fromVideoUs - advanced) < FOLLOW_US) {
    return { t: main.fromVideoUs, stalledUs: 0 };
  }
  if (main?.buffering && s.stalledUs < MAX_STALL_US) {
    return { t: s.t, stalledUs: s.stalledUs + dtWallUs };
  }
  // Gave up waiting: run on wall time and do not wait again until the video
  // has caught up (otherwise playback would crawl in MAX_STALL_US steps).
  return { t: advanced, stalledUs: main?.buffering ? s.stalledUs : 0 };
}

/** Reads a <video> element into the clock's view of it. */
export function readMain(v: HTMLVideoElement | null, outStartUs: number, sourceInUs: number, speed: number): MainVideo | null {
  if (!v) return null;
  const atEnd = v.ended || (Number.isFinite(v.duration) && v.currentTime >= v.duration - 0.05);
  const playing = !v.paused && !v.seeking && !atEnd && v.readyState >= 3;
  return {
    fromVideoUs: playing ? outStartUs + (v.currentTime * 1e6 - sourceInUs) / (speed || 1) : null,
    buffering: !atEnd && (v.seeking || v.readyState < 3),
  };
}
