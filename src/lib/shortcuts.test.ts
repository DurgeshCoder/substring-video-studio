import { describe, expect, it } from "vitest";
import { SHORTCUTS, conflicts, formatCombo, isMac, matches } from "./shortcuts";

const ev = (code: string, m: { meta?: boolean; ctrl?: boolean; shift?: boolean; alt?: boolean } = {}) =>
  ({ code, metaKey: !!m.meta, ctrlKey: !!m.ctrl, shiftKey: !!m.shift, altKey: !!m.alt });

describe("shortcut registry (Camtasia for Mac defaults)", () => {
  it("has no key bound to two actions", () => {
    expect(conflicts()).toEqual([]);
  });
  it("matches Camtasia keys with exact modifiers", () => {
    // Mod is ⌘ on macOS and Ctrl elsewhere.
    const mod = (o: Record<string, boolean> = {}) => ({ ...o, [isMac ? "meta" : "ctrl"]: true });
    expect(matches("split", ev("KeyT", mod()))).toBe(true);
    expect(matches("splitAll", ev("KeyT", mod({ shift: true })))).toBe(true);
    expect(matches("split", ev("KeyT", mod({ shift: true })))).toBe(false);
    expect(matches("addTransition", ev("KeyT", { shift: true }))).toBe(true);
    expect(matches("tabTransitions", ev("KeyT"))).toBe(true);
    expect(matches("zoomFit", ev("Digit0", mod({ shift: true })))).toBe(true);
    expect(matches("stepForward", ev("Period"))).toBe(true);
    expect(matches("stepBack", ev("Comma"))).toBe(true);
    expect(matches("playPause", ev("Space"))).toBe(true);
    expect(matches("rippleDelete", ev("Backspace", mod()))).toBe(true);
    expect(matches("delete", ev("Backspace"))).toBe(true);
    if (isMac) {
      expect(matches("prevClip", ev("Comma", { ctrl: true }))).toBe(true);
      expect(matches("settings", ev("Comma", { meta: true }))).toBe(true);
      expect(matches("returnPlayhead", ev("Space", { ctrl: true, alt: true }))).toBe(true);
    }
  });
  it("every shortcut has a label and at least one key", () => {
    for (const s of SHORTCUTS) {
      expect(s.label.length).toBeGreaterThan(2);
      expect(s.keys.length).toBeGreaterThan(0);
    }
  });
  it("formats combos", () => {
    expect(formatCombo("Space")).toBe("Space");
    expect(formatCombo("Shift+K+J")).toMatch(/K\+J$/);
  });
});
