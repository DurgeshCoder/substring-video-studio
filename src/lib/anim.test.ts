import { describe, expect, it } from "vitest";
import { overlayFrame, easeOutCubic, easeOutBack, POP_FROM } from "./anim";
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
    expect(overlayFrame(base, 3_000_000, 1920, 1080)).toEqual({ visible: true, alpha: 1, dx: 0, dy: 0, scale: 1, blurAlpha: 0 });
  });
  it("fades out over the last 0.5 s", () => {
    expect(overlayFrame(base, 5_750_000, 1920, 1080).alpha).toBeCloseTo(0.5);
  });
  it("zooms from 0.85 with ease-out and back with ease-in", () => {
    const z: Overlay = { ...base, animIn: { kind: "zoom", durationUs: 500_000 }, animOut: { kind: "zoom", durationUs: 500_000 } };
    expect(overlayFrame(z, 2_000_000, 1920, 1080).scale).toBeCloseTo(0.85);
    expect(overlayFrame(z, 2_250_000, 1920, 1080).scale).toBeCloseTo(0.85 + 0.15 * easeOutCubic(0.5));
    expect(overlayFrame(z, 4_000_000, 1920, 1080).scale).toBe(1);
    expect(overlayFrame(z, 6_000_000, 1920, 1080).scale).toBeCloseTo(0.85);
  });
  it("cross-dissolves a blurred copy for blur in/out", () => {
    const b: Overlay = { ...base, animIn: { kind: "blur", durationUs: 500_000 }, animOut: { kind: "blur", durationUs: 500_000 } };
    expect(overlayFrame(b, 2_000_000, 1920, 1080)).toMatchObject({ alpha: 0, blurAlpha: 1 });
    expect(overlayFrame(b, 2_250_000, 1920, 1080).blurAlpha).toBeCloseTo(0.5);
    expect(overlayFrame(b, 4_000_000, 1920, 1080).blurAlpha).toBe(0);
    expect(overlayFrame(b, 5_750_000, 1920, 1080).blurAlpha).toBeCloseTo(0.5);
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
  it("pops from 50% with an overshoot and slides down/right (mirrors compile.rs)", () => {
    const p: Overlay = { ...base, animIn: { kind: "pop", durationUs: 500_000 }, animOut: { kind: "slideDown", durationUs: 500_000 } };
    expect(overlayFrame(p, 2_000_000, 1920, 1080).scale).toBeCloseTo(POP_FROM);
    const peak = Math.max(...[0.6, 0.7, 0.8, 0.9].map((q) => overlayFrame(p, 2_000_000 + q * 500_000, 1920, 1080).scale));
    expect(peak).toBeGreaterThan(1.02);
    expect(overlayFrame(p, 2_500_000, 1920, 1080).scale).toBeCloseTo(1);
    expect(easeOutBack(1)).toBeCloseTo(1);
    expect(overlayFrame(p, 6_000_000, 1920, 1080).dy).toBe(54);
    const r: Overlay = { ...base, animIn: { kind: "slideRight", durationUs: 500_000 } };
    expect(overlayFrame(r, 2_000_000, 1920, 1080).dx).toBe(-96);
  });
});
