import { describe, expect, it } from "vitest";
import type { Layout, Transcript } from "@/ipc/types";
import { activeWord, outputTimes, searchSegments, wordOutput, wordSpan } from "./transcript";

const word = (id: string, s: number, e: number, text: string, unsupported = false) => ({ id, startUs: s, endUs: e, text, p: 0.9, unsupported });
const t: Transcript = {
  assetId: "A", engine: "whisper.cpp", model: "m", language: "en", configKey: "k", wordTiming: "dtw", notes: [], createdAt: "",
  words: [word("w0", 1_000_000, 1_300_000, "Hello"), word("w1", 1_400_000, 1_700_000, "uh"), word("w2", 2_000_000, 2_300_000, "Spring"), word("w3", 2_400_000, 2_800_000, "Boot."), word("w4", 9_000_000, 9_100_000, "zz", true)],
  segments: [{ id: "s0", startUs: 1_000_000, endUs: 2_800_000, firstWord: 0, endWord: 5 }],
};
// Part 1 keeps 0–1.35 s, part 2 keeps 1.9–10 s at 2× speed (the "uh" was cut).
const layout: Layout = {
  totalUs: 5_400_000, joins: [], fadeIn: { videoUs: 0, audioUs: 0 }, fadeOut: { videoUs: 0, audioUs: 0 },
  parts: [
    { partId: "p1", assetId: "A", sourceInUs: 0, sourceOutUs: 1_350_000, outStartUs: 0, outEndUs: 1_350_000, speed: 1, volume: 1, audioLeadFadeUs: 0, audioTailFadeUs: 0 },
    { partId: "p2", assetId: "A", sourceInUs: 1_900_000, sourceOutUs: 10_000_000, outStartUs: 1_350_000, outEndUs: 5_400_000, speed: 2, volume: 1, audioLeadFadeUs: 0, audioTailFadeUs: 0 },
  ],
};

describe("transcript on the edited timeline", () => {
  it("maps kept words through trims and speed, and reports cut words", () => {
    expect(wordOutput(layout, "A", t.words[0])).toEqual({ startUs: 1_000_000, endUs: 1_300_000 });
    expect(wordOutput(layout, "A", t.words[1])).toBeNull();
    expect(wordOutput(layout, "A", t.words[2])).toEqual({ startUs: 1_400_000, endUs: 1_550_000 });
  });
  it("finds the word at the playhead, skipping cut and unsupported words", () => {
    const times = outputTimes(layout, t);
    expect(times[4]).toBeNull();
    expect(activeWord(t, times, 1_100_000)).toBe("w0");
    expect(activeWord(t, times, 1_450_000)).toBe("w2");
    expect(activeWord(t, times, 0)).toBeNull();
  });
  it("selects contiguous spans and searches corrected text", () => {
    expect(wordSpan(t, "w3", "w1")).toEqual(["w1", "w2", "w3"]);
    expect(wordSpan(t, "w0", "nope")).toEqual([]);
    const fixed = { ...t, words: t.words.map((w) => (w.id === "w2" ? { ...w, corrected: "SpringBoot" } : w)) };
    expect([...searchSegments(fixed, "springboot")]).toEqual(["s0"]);
    expect(searchSegments(t, " ").size).toBe(0);
  });
});
