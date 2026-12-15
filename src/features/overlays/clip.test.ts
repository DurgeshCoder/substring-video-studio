import { describe, expect, it } from "vitest";
import type { ClipInfo, Layout, Overlay, Timeline } from "@/ipc/types";
import { clipBox, clipGainAt, clipOverlay, trimClip } from "./clip";
import { freeTrack } from "./commit";

const info: ClipInfo = { path: "/c/broll.mp4", name: "broll.mp4", durationUs: 8_000_000, width: 1280, height: 720, hasAudio: true };
const frame = { w: 1920, h: 1080 };

describe("video clips on tracks", () => {
  it("places a muted picture-in-picture box that keeps the clip aspect", () => {
    const b = clipBox(info, frame);
    expect((b.w * frame.w) / (b.h * frame.h)).toBeCloseTo(16 / 9);
    expect(b.x + b.w).toBeLessThan(1);
    expect(b.y + b.h).toBeLessThan(1);
    const tall = clipBox({ width: 720, height: 1280 }, frame);
    expect(tall.h).toBeLessThanOrEqual(0.6);
    const o = clipOverlay("v", info, 1_000_000, 5_000_000, 2, frame);
    expect(o).toMatchObject({ kind: "video", track: 2, startUs: 1_000_000, endUs: 5_000_000 });
    expect(o.clip?.volume).toBe(0);
  });
  it("trims the start without moving the picture in time and stays inside the file", () => {
    const o = clipOverlay("v", info, 1_000_000, 60_000_000, 0, frame);
    const t = trimClip(o, "start", 3_000_000, 60_000_000);
    expect(t.startUs).toBe(3_000_000);
    expect(t.clip?.sourceInUs).toBe(2_000_000);
    expect(trimClip(o, "start", 0, 60_000_000).startUs).toBe(1_000_000); // file starts at 0
    expect(trimClip(o, "end", 99_000_000, 60_000_000).endUs).toBe(9_000_000); // file is 8 s
    expect(trimClip(t, "end", 99_000_000, 60_000_000).endUs).toBe(9_000_000);
  });
  it("hears only clips with audio and volume, under the lecture fades", () => {
    const layout = { totalUs: 10_000_000, fadeIn: { videoUs: 0, audioUs: 2_000_000 }, fadeOut: { videoUs: 0, audioUs: 0 } } as Layout;
    const o = clipOverlay("v", info, 0, 10_000_000, 0, frame);
    expect(clipGainAt(o, 1_000_000, layout)).toBe(0); // muted by default
    const loud = { ...o, clip: { ...o.clip!, volume: 0.8 } };
    expect(clipGainAt(loud, 1_000_000, layout)).toBeCloseTo(0.4);
    expect(clipGainAt(loud, 9_000_000, layout)).toBe(0); // after the clip
    expect(clipGainAt({ ...loud, clip: { ...loud.clip!, hasAudio: false } }, 3_000_000, layout)).toBe(0);
  });
  it("puts new items on the lowest track free of overlays, clips and audio", () => {
    const ov = { id: "o", track: 0, startUs: 0, endUs: 5_000_000 } as Overlay;
    const t = { overlays: [ov], music: [{ id: "m", track: 1, startUs: 0, durationUs: 9_000_000 }] } as unknown as Timeline;
    expect(freeTrack(t, 1_000_000, 2_000_000)).toBe(2);
    expect(freeTrack(t, 6_000_000, 7_000_000)).toBe(0);
  });
});
