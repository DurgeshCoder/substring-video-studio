import { describe, expect, it } from "vitest";
import type { Layout, MusicClip } from "@/ipc/types";
import { fitFades, musicGainAt } from "./music";

const clip: MusicClip = {
  id: "m", path: "/m.mp3", name: "m", startUs: 2_000_000, sourceInUs: 0, durationUs: 10_000_000,
  assetDurationUs: 60_000_000, volume: 0.5, fadeInUs: 1_000_000, fadeOutUs: 2_000_000, track: 0,
};
const layout = { totalUs: 20_000_000, parts: [], joins: [], fadeIn: { videoUs: 0, audioUs: 0 }, fadeOut: { videoUs: 3_000_000, audioUs: 3_000_000 } } as Layout;

describe("music gain (mirrors compile.rs)", () => {
  it("is silent outside the clip and ramps linearly in and out", () => {
    expect(musicGainAt(clip, 1_999_999, layout)).toBe(0);
    expect(musicGainAt(clip, 2_500_000, layout)).toBeCloseTo(0.25);
    expect(musicGainAt(clip, 6_000_000, layout)).toBeCloseTo(0.5);
    expect(musicGainAt(clip, 11_000_000, layout)).toBeCloseTo(0.25);
    expect(musicGainAt(clip, 12_000_000, layout)).toBe(0);
  });
  it("follows the lecture fade-out and stops at the lecture end", () => {
    const long = { ...clip, startUs: 0, durationUs: 40_000_000, fadeInUs: 0, fadeOutUs: 0 };
    expect(musicGainAt(long, 18_500_000, layout)).toBeCloseTo(0.25);
    expect(musicGainAt(long, 20_000_000, layout)).toBe(0);
  });
  it("keeps fades inside the clip", () => {
    const f = fitFades({ ...clip, durationUs: 1_500_000 });
    expect(f.fadeInUs + f.fadeOutUs).toBeLessThanOrEqual(1_500_000);
  });
});
