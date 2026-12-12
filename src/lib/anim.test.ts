import { describe, expect, it } from "vitest";
import { overlayFrame, easeOutCubic } from "./anim";
import { timecode, parseTimecode, duration } from "./utils";
import type { Overlay } from "@/ipc/types";

const base: Overlay = {
  id: "o", kind: "text", name: "Title", track: 0, startUs: 2_000_000, endUs: 6_000_000,
  x: 0.1, y: 0.7, w: 0.5, h: 0.1, opacity: 1,
  animIn: { kind: "slideUp", durationUs: 500_000 }, animOut: { kind: "fade", durationUs: 500_000 },
  style: {}, text: "x", imagePath: null, rasterPath: null,
};

describe("overlay animation (mirrors compile.rs)", () => {
  it("is hidden outside its interval", () => {
    expect(overlayFrame(base, 1_999_999, 1920, 1080).visible).toBe(false);
  });
  it("slides up 5% of height with ease-out and fades in linearly", () => {
    const f0 = overlayFrame(base, 2_000_000, 1920, 1080);
    expect(f0.alpha).toBe(0);
    expect(f0.dy).toBe(54);
    const mid = overlayFrame(base, 2_250_000, 1920, 1080);
    expect(mid.alpha).toBeCloseTo(0.5);
    expect(mid.dy).toBeCloseTo((1 - easeOutCubic(0.5)) * 54);
    expect(overlayFrame(base, 3_000_000, 1920, 1080)).toEqual({ visible: true, alpha: 1, dx: 0, dy: 0 });
  });
  it("fades out over the last 0.5 s", () => {
    expect(overlayFrame(base, 5_750_000, 1920, 1080).alpha).toBeCloseTo(0.5);
  });
});

describe("time formatting", () => {
  it("formats and parses timecodes", () => {
    expect(timecode(61_500_000, 30)).toBe("00:01:01:15");
    expect(parseTimecode("00:01:01:15", 30)).toBe(61_500_000);
    expect(parseTimecode("1:30")).toBe(90_000_000);
    expect(parseTimecode("abc")).toBeNull();
    expect(duration(1_399_100_000)).toBe("23:19");
  });
});

