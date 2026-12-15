import { describe, expect, it } from "vitest";
import type { Layout } from "@/ipc/types";
import { mixAt, upcoming } from "./mix";

const layout: Layout = {
  totalUs: 19_000_000,
  parts: [
    { partId: "a", assetId: "A", sourceInUs: 1_000_000, sourceOutUs: 11_000_000, outStartUs: 0, outEndUs: 10_000_000, speed: 1, volume: 1, audioLeadFadeUs: 0, audioTailFadeUs: 0 },
    { partId: "b", assetId: "B", sourceInUs: 0, sourceOutUs: 10_000_000, outStartUs: 9_000_000, outEndUs: 19_000_000, speed: 1, volume: 1, audioLeadFadeUs: 0, audioTailFadeUs: 0 },
  ],
  joins: [{ kind: "crossfade", requestedUs: 1_000_000, effectiveUs: 1_000_000, clamped: false, outStartUs: 9_000_000, tightenedUs: 0, speechGapUs: null, flashUs: 0 }],
  fadeIn: { videoUs: 1_000_000, audioUs: 500_000 },
  fadeOut: { videoUs: 1_000_000, audioUs: 1_000_000 },
};

describe("mixAt", () => {
  it("maps through part speed", () => {
    const fast: Layout = { ...layout, joins: [{ ...layout.joins[0], kind: "cut", effectiveUs: 0 }], parts: [{ ...layout.parts[0], speed: 4 }, layout.parts[1]] };
    const m = mixAt(fast, 2_000_000);
    expect(m.layers[0]).toMatchObject({ index: 0, sourceUs: 9_000_000, rate: 4 });
  });
  it("dips through black in place when a transition cannot overlap", () => {
    const cutAt = 10_000_000;
    const flash: Layout = { ...layout, parts: [layout.parts[0], { ...layout.parts[1], outStartUs: cutAt, outEndUs: 20_000_000 }], totalUs: 20_000_000,
      joins: [{ ...layout.joins[0], effectiveUs: 0, outStartUs: cutAt, flashUs: 400_000 }] };
    expect(mixAt(flash, cutAt).black).toBeCloseTo(1);
    expect(mixAt(flash, cutAt - 100_000).black).toBeCloseTo(0.5);
    expect(mixAt(flash, cutAt + 100_000).black).toBeCloseTo(0.5);
    expect(mixAt(flash, cutAt - 300_000).black).toBe(0);
    expect(mixAt(flash, cutAt + 100_000).layers).toHaveLength(1); // nothing overlaps
  });
  it("zooms and blurs joins", () => {
    const z = mixAt({ ...layout, joins: [{ ...layout.joins[0], kind: "zoom" }] }, 9_500_000);
    expect(z.layers[0].scale).toBeCloseTo(1.5);
    const b = mixAt({ ...layout, joins: [{ ...layout.joins[0], kind: "blur" }] }, 9_500_000);
    expect(b.layers[0].blur).toBeGreaterThan(0);
    expect(b.layers[1].opacity).toBeCloseTo(0.5);
  });
  it("maps output time to source time", () => {
    const m = mixAt(layout, 5_000_000);
    expect(m.layers).toHaveLength(1);
    expect(m.layers[0]).toMatchObject({ index: 0, sourceUs: 6_000_000, opacity: 1, volume: 1 });
    expect(m.black).toBe(0);
  });
  it("crossfades in the overlap", () => {
    const m = mixAt(layout, 9_500_000);
    expect(m.layers.map((l) => l.index)).toEqual([0, 1]);
    expect(m.layers[1].opacity).toBeCloseTo(0.5);
    expect(m.layers[0].volume).toBeCloseTo(0.5);
    expect(m.layers[1].sourceUs).toBe(500_000);
  });
  it("dips through black", () => {
    const dip = { ...layout, joins: [{ ...layout.joins[0], kind: "dip" as const }] };
    expect(mixAt(dip, 9_500_000).black).toBeCloseTo(1);
    expect(mixAt(dip, 9_250_000).black).toBeCloseTo(0.5);
    expect(mixAt(dip, 9_250_000).layers[0].opacity).toBe(1);
  });
  it("applies lecture fades with the shorter audio fade", () => {
    const m = mixAt(layout, 250_000);
    expect(m.black).toBeCloseTo(0.75);
    expect(m.layers[0].volume).toBeCloseTo(0.5);
    expect(mixAt(layout, 600_000).layers[0].volume).toBe(1);
    expect(mixAt(layout, 18_500_000).black).toBeCloseTo(0.5);
  });
  it("finds upcoming parts", () => {
    expect(upcoming(layout, 7_000_000, 3_000_000)).toBe(1);
    expect(upcoming(layout, 2_000_000, 3_000_000)).toBeNull();
  });
  it("applies join smoothing envelopes over padding", () => {
    const sm = { ...layout, parts: [{ ...layout.parts[0], audioTailFadeUs: 2_000_000 }, { ...layout.parts[1], audioLeadFadeUs: 2_000_000 }] };
    expect(mixAt(sm, 5_000_000).layers[0].volume).toBe(1);
    // 1.5 s before part A ends (source 9.5 of 11): tail gain 0.75.
    expect(mixAt(sm, 8_500_000).layers[0].volume).toBeCloseTo(0.75);
    // Overlap midpoint: A gain 0.25 × xfade 0.5; B gain 0.25 × xfade 0.5.
    const m = mixAt(sm, 9_500_000);
    expect(m.layers[0].volume).toBeCloseTo(0.125);
    expect(m.layers[1].volume).toBeCloseTo(0.125);
  });
});
