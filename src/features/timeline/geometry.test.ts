import { describe, expect, it } from "vitest";
import { fmtRuler, snapUs, tickStep } from "./geometry";

describe("timeline geometry", () => {
  it("chooses readable tick steps", () => {
    expect(tickStep(1)).toBe(120);
    expect(tickStep(100)).toBe(1);
    expect(tickStep(1000)).toBe(0.1);
  });
  it("formats ruler labels", () => {
    expect(fmtRuler(75, 5)).toBe("1:15");
    expect(fmtRuler(3725, 60)).toBe("1:02:05");
    expect(fmtRuler(1.5, 0.5)).toBe("0:01.5");
  });
  it("snaps only within tolerance and only when enabled", () => {
    expect(snapUs(1_050_000, [1_000_000], 100, true)).toEqual({ us: 1_000_000, snapped: 1_000_000 });
    expect(snapUs(1_200_000, [1_000_000], 100, true).snapped).toBeNull();
    expect(snapUs(1_050_000, [1_000_000], 100, false).snapped).toBeNull();
  });
});
