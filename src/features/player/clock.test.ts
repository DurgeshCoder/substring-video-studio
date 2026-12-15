import { describe, expect, it } from "vitest";
import { MAX_STALL_US, stepClock } from "./clock";

const frame = 16_667;

describe("preview clock", () => {
  it("advances on wall time × preview speed when nothing steers it", () => {
    expect(stepClock({ t: 0, stalledUs: 0 }, frame, 1, null).t).toBe(frame);
    expect(stepClock({ t: 0, stalledUs: 0 }, frame, 2, null).t).toBe(2 * frame);
  });
  it("follows a playing video that is close", () => {
    const s = stepClock({ t: 1_000_000, stalledUs: 0 }, frame, 1, { fromVideoUs: 1_020_000, buffering: false });
    expect(s.t).toBe(1_020_000);
  });
  it("holds briefly for a buffering video, then moves on (never freezes)", () => {
    let s = { t: 5_000_000, stalledUs: 0 };
    let held = 0;
    for (let i = 0; i < 120; i++) {
      const next = stepClock(s, frame, 1, { fromVideoUs: null, buffering: true });
      if (next.t === s.t) held++;
      s = next;
    }
    expect(held * frame).toBeLessThanOrEqual(MAX_STALL_US + frame);
    expect(s.t).toBeGreaterThan(5_000_000 + 1_000_000);
  });
  it("does not wait for a video that has ended (stuck-at-cut bug)", () => {
    const s = stepClock({ t: 9_990_000, stalledUs: 0 }, frame, 1, { fromVideoUs: null, buffering: false });
    expect(s.t).toBe(9_990_000 + frame);
  });
});
