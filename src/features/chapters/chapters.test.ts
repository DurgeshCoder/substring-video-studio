import { describe, expect, it } from "vitest";
import { chapterStamp } from "./ChaptersPanel";

describe("chapterStamp", () => {
  it("matches the backend YouTube format", () => {
    expect(chapterStamp(0, false)).toBe("00:00");
    expect(chapterStamp(473_900_000, false)).toBe("07:53");
    expect(chapterStamp(3_725_000_000, true)).toBe("1:02:05");
    expect(chapterStamp(-5, false)).toBe("00:00");
  });
});
