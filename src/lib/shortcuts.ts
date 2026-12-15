/**
 * Keyboard shortcut registry. Defaults follow Camtasia for Mac (TechSmith's
 * "Camtasia Editor Shortcuts" page) so the creator's muscle memory carries over;
 * a few editor-only extras (I/O, arrows, S) are marked `extra`.
 * One source of truth for the key handler, tooltips, the shortcuts sheet and Settings.
 */

export type ShortcutGroup = "Playback & navigation" | "Timeline editing" | "Timeline view" | "Panels & tabs" | "Appearance" | "Project";

export type ShortcutId =
  | "playPause" | "returnPlayhead" | "stop" | "stepBack" | "stepForward" | "stepBackSec" | "stepForwardSec"
  | "frameBackHold" | "frameForwardHold" | "halfBackHold" | "halfForwardHold"
  | "prevClip" | "nextClip" | "toStart" | "toEnd" | "markIn" | "markOut" | "clearInOut"
  | "split" | "splitAll" | "delete" | "rippleDelete" | "cut" | "copy" | "paste" | "duplicate" | "undo" | "redo"
  | "deselect" | "addTransition" | "addAnnotation" | "snapping" | "selectTool" | "bladeTool"
  | "zoomIn" | "zoomOut" | "zoomFit" | "zoomMax" | "zoomSelection"
  | "toolsPanel" | "propertiesPanel" | "timelinePanel" | "tabMedia" | "tabLibrary" | "tabAnnotations" | "tabTransitions" | "tabAnimations"
  | "uiZoomIn" | "uiZoomOut" | "uiZoomReset" | "toggleTheme" | "previewFaster" | "previewSlower" | "addMusic" | "addClip"
  | "importMedia" | "newProject" | "home" | "save" | "export" | "settings" | "fullScreen" | "shortcuts";

export interface Shortcut {
  id: ShortcutId;
  label: string;
  group: ShortcutGroup;
  /** Key combos, e.g. "Mod+Shift+T", "Ctrl+,", "Space". The first one is shown in tooltips. */
  keys: string[];
  /** Handled by a key chord (K held + J/L); shown in the sheet, not matched by `matches`. */
  chord?: boolean;
  /** Not a Camtasia shortcut (AI Video Studio addition). */
  extra?: boolean;
}

export const SHORTCUTS: Shortcut[] = [
  { id: "playPause", label: "Play / pause", group: "Playback & navigation", keys: ["Space"] },
  { id: "returnPlayhead", label: "Return playhead to where playback started", group: "Playback & navigation", keys: ["Ctrl+Alt+Space"] },
  { id: "stop", label: "Stop playback", group: "Playback & navigation", keys: ["K"] },
  { id: "stepBack", label: "Step backward one frame", group: "Playback & navigation", keys: [",", "ArrowLeft"] },
  { id: "stepForward", label: "Step forward one frame", group: "Playback & navigation", keys: [".", "ArrowRight"] },
  { id: "frameBackHold", label: "Step backward one frame", group: "Playback & navigation", keys: ["K+J"], chord: true },
  { id: "frameForwardHold", label: "Step forward one frame", group: "Playback & navigation", keys: ["K+L"], chord: true },
  { id: "halfBackHold", label: "Step backward ½ second", group: "Playback & navigation", keys: ["Shift+K+J"], chord: true },
  { id: "halfForwardHold", label: "Step forward ½ second", group: "Playback & navigation", keys: ["Shift+K+L"], chord: true },
  { id: "stepBackSec", label: "Step backward one second", group: "Playback & navigation", keys: ["Shift+ArrowLeft"], extra: true },
  { id: "stepForwardSec", label: "Step forward one second", group: "Playback & navigation", keys: ["Shift+ArrowRight"], extra: true },
  { id: "previewFaster", label: "Preview faster (1.25× → 1.5× → 2×)", group: "Playback & navigation", keys: ["Shift+."], extra: true },
  { id: "previewSlower", label: "Preview slower (back to 1×)", group: "Playback & navigation", keys: ["Shift+,"], extra: true },
  { id: "prevClip", label: "Move playhead to previous clip", group: "Playback & navigation", keys: ["Ctrl+,", "ArrowUp"] },
  { id: "nextClip", label: "Move playhead to next clip", group: "Playback & navigation", keys: ["Ctrl+.", "ArrowDown"] },
  { id: "toStart", label: "Jump to beginning of timeline", group: "Playback & navigation", keys: ["Mod+Enter", "Home"] },
  { id: "toEnd", label: "Jump to end of timeline", group: "Playback & navigation", keys: ["Mod+Shift+Enter", "End"] },
  { id: "markIn", label: "Set selection start (in point)", group: "Playback & navigation", keys: ["I"], extra: true },
  { id: "markOut", label: "Set selection end (out point)", group: "Playback & navigation", keys: ["O"], extra: true },
  { id: "clearInOut", label: "Clear selection range", group: "Playback & navigation", keys: ["X"], extra: true },

  { id: "split", label: "Split selected media at playhead", group: "Timeline editing", keys: ["Mod+T", "S"] },
  { id: "splitAll", label: "Split all tracks at playhead", group: "Timeline editing", keys: ["Mod+Shift+T"] },
  { id: "delete", label: "Delete", group: "Timeline editing", keys: ["Backspace", "Delete"] },
  { id: "rippleDelete", label: "Ripple delete", group: "Timeline editing", keys: ["Mod+Backspace"] },
  { id: "cut", label: "Cut overlay", group: "Timeline editing", keys: ["Mod+X"] },
  { id: "copy", label: "Copy overlay", group: "Timeline editing", keys: ["Mod+C"] },
  { id: "paste", label: "Paste overlay at playhead", group: "Timeline editing", keys: ["Mod+V"] },
  { id: "duplicate", label: "Duplicate part or overlay", group: "Timeline editing", keys: ["Mod+D"] },
  { id: "undo", label: "Undo", group: "Timeline editing", keys: ["Mod+Z"] },
  { id: "redo", label: "Redo", group: "Timeline editing", keys: ["Mod+Shift+Z"] },
  { id: "deselect", label: "Deselect all", group: "Timeline editing", keys: ["Mod+Shift+A", "Escape"] },
  { id: "addTransition", label: "Add last used transition (selected join, or the one nearest the playhead)", group: "Timeline editing", keys: ["Shift+T"] },
  { id: "addAnnotation", label: "Add annotation (callout) at playhead", group: "Timeline editing", keys: ["Shift+N"] },
  { id: "snapping", label: "Enable / disable timeline snapping", group: "Timeline editing", keys: ["Mod+Shift+;"] },
  { id: "selectTool", label: "Select tool", group: "Timeline editing", keys: ["V"], extra: true },
  { id: "bladeTool", label: "Blade tool (click a part to split)", group: "Timeline editing", keys: ["C"], extra: true },

  { id: "zoomIn", label: "Zoom in", group: "Timeline view", keys: ["Mod+Shift+="] },
  { id: "zoomOut", label: "Zoom out", group: "Timeline view", keys: ["Mod+Shift+-"] },
  { id: "zoomFit", label: "Zoom to fit (show all media)", group: "Timeline view", keys: ["Mod+Shift+0"] },
  { id: "zoomMax", label: "Zoom to max", group: "Timeline view", keys: ["Mod+Shift+9"] },
  { id: "zoomSelection", label: "Zoom to selection (in–out)", group: "Timeline view", keys: ["Mod+Shift+8"] },

  { id: "toolsPanel", label: "Show / hide tools panel", group: "Panels & tabs", keys: ["Mod+1"] },
  { id: "propertiesPanel", label: "Show / hide properties panel", group: "Panels & tabs", keys: ["Mod+2"] },
  { id: "timelinePanel", label: "Show / hide timeline", group: "Panels & tabs", keys: ["Mod+3"] },
  { id: "tabMedia", label: "Open media bin", group: "Panels & tabs", keys: ["B"] },
  { id: "tabLibrary", label: "Open library (overlays)", group: "Panels & tabs", keys: ["R"] },
  { id: "tabAnnotations", label: "Open annotations (overlays)", group: "Panels & tabs", keys: ["N"] },
  { id: "tabTransitions", label: "Open transitions", group: "Panels & tabs", keys: ["T"] },
  { id: "tabAnimations", label: "Open animations (transitions panel)", group: "Panels & tabs", keys: ["A"] },

  { id: "uiZoomIn", label: "Zoom interface in (bigger text and buttons)", group: "Appearance", keys: ["Mod+=", "Mod+NumpadAdd"], extra: true },
  { id: "uiZoomOut", label: "Zoom interface out", group: "Appearance", keys: ["Mod+-", "Mod+NumpadSubtract"], extra: true },
  { id: "uiZoomReset", label: "Actual size (100%)", group: "Appearance", keys: ["Mod+0"], extra: true },
  { id: "toggleTheme", label: "Switch dark / light theme", group: "Appearance", keys: ["Mod+Shift+L"], extra: true },

  { id: "addMusic", label: "Add audio (music, sound) on a free track", group: "Project", keys: ["Mod+Shift+M"], extra: true },
  { id: "addClip", label: "Add video clip (B-roll, picture-in-picture)", group: "Project", keys: ["Mod+Shift+B"], extra: true },
  { id: "importMedia", label: "Import media", group: "Project", keys: ["Mod+I"] },
  { id: "newProject", label: "New project", group: "Project", keys: ["Mod+N"] },
  { id: "home", label: "Home (all lectures)", group: "Project", keys: ["Mod+."] },
  { id: "save", label: "Save project (changes are saved automatically)", group: "Project", keys: ["Mod+S"] },
  { id: "export", label: "Export", group: "Project", keys: ["Mod+E"] },
  { id: "settings", label: "Settings", group: "Project", keys: ["Mod+,"] },
  { id: "fullScreen", label: "Enter / exit full screen", group: "Project", keys: ["Mod+Shift+F"] },
  { id: "shortcuts", label: "Keyboard shortcuts", group: "Project", keys: ["Mod+/", "Shift+/"], extra: true },
];

const BY_ID = new Map(SHORTCUTS.map((s) => [s.id, s]));

export const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

/** KeyboardEvent.code for each key name used in combos (layout-independent, unaffected by Shift). */
const CODE: Record<string, string> = {
  Space: "Space", Enter: "Enter", Escape: "Escape", Backspace: "Backspace", Delete: "Delete", Home: "Home", End: "End",
  ArrowLeft: "ArrowLeft", ArrowRight: "ArrowRight", ArrowUp: "ArrowUp", ArrowDown: "ArrowDown",
  ",": "Comma", ".": "Period", ";": "Semicolon", "=": "Equal", "-": "Minus", "/": "Slash", NumpadAdd: "NumpadAdd", NumpadSubtract: "NumpadSubtract",
};
const codeOf = (k: string) => CODE[k] ?? (/^[A-Z]$/.test(k) ? `Key${k}` : /^\d$/.test(k) ? `Digit${k}` : k);

interface Combo { code: string; mod: boolean; ctrl: boolean; shift: boolean; alt: boolean }
function parse(combo: string): Combo {
  const parts = combo.split("+");
  // "Mod+Shift+=" splits fine; a literal "+" key is never used.
  const key = parts[parts.length - 1];
  const mods = new Set(parts.slice(0, -1));
  return { code: codeOf(key), mod: mods.has("Mod"), ctrl: mods.has("Ctrl"), shift: mods.has("Shift"), alt: mods.has("Alt") };
}
const PARSED = new Map(SHORTCUTS.filter((s) => !s.chord).map((s) => [s.id, s.keys.map(parse)]));

/** Whether a key event triggers a shortcut (exact modifiers; Mod = ⌘ on macOS, Ctrl elsewhere). */
export function matches(id: ShortcutId, e: Pick<KeyboardEvent, "code" | "metaKey" | "ctrlKey" | "shiftKey" | "altKey">): boolean {
  const combos = PARSED.get(id);
  if (!combos) return false;
  const modDown = isMac ? e.metaKey : e.ctrlKey;
  const ctrlDown = isMac ? e.ctrlKey : false;
  return combos.some((c) => c.code === e.code && c.mod === modDown && (isMac ? c.ctrl === ctrlDown : true) && c.shift === e.shiftKey && c.alt === e.altKey && (isMac || !e.metaKey));
}

/** The shortcut (if any) a key event triggers, in registry order. */
export function shortcutFor(e: KeyboardEvent): ShortcutId | null {
  for (const s of SHORTCUTS) if (!s.chord && matches(s.id, e)) return s.id;
  return null;
}

const GLYPH: Record<string, string> = {
  Mod: isMac ? "⌘" : "Ctrl+", Ctrl: isMac ? "⌃" : "Ctrl+", Alt: isMac ? "⌥" : "Alt+", Shift: isMac ? "⇧" : "Shift+",
  Enter: "↩", Backspace: "⌫", Delete: "⌦", Escape: "Esc", Space: "Space", ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓",
  Home: "Home", End: "End", "=": "+", NumpadAdd: "+", NumpadSubtract: "−",
};
const ORDER = ["Ctrl", "Alt", "Shift", "Mod"]; // Apple order: ⌃ ⌥ ⇧ ⌘

/** Human-readable combo, e.g. "⇧⌘T". */
export function formatCombo(combo: string): string {
  if (combo.includes("+K+") || combo.startsWith("K+")) {
    // Chords: "Shift+K+J" → "⇧ K+J"
    const shift = combo.startsWith("Shift+");
    return `${shift ? GLYPH.Shift : ""}${combo.replace(/^Shift\+/, "")}`;
  }
  const parts = combo.split("+");
  const key = parts[parts.length - 1];
  const mods = parts.slice(0, -1).sort((a, b) => ORDER.indexOf(a) - ORDER.indexOf(b));
  return mods.map((m) => GLYPH[m] ?? m).join("") + (GLYPH[key] ?? key);
}

/** Primary combo for a shortcut, formatted for a tooltip. */
export function kbd(id: ShortcutId): string {
  const s = BY_ID.get(id);
  return s ? formatCombo(s.keys[0]) : "";
}

export function shortcut(id: ShortcutId): Shortcut | undefined {
  return BY_ID.get(id);
}

/** Every combo bound to more than one action (should be empty). */
export function conflicts(): string[] {
  const seen = new Map<string, ShortcutId>();
  const out: string[] = [];
  for (const s of SHORTCUTS) {
    if (s.chord) continue;
    for (const k of s.keys) {
      const c = parse(k);
      const key = `${c.code}|${c.mod}|${c.ctrl}|${c.shift}|${c.alt}`;
      const prev = seen.get(key);
      if (prev && prev !== s.id) out.push(`${k}: ${prev} / ${s.id}`);
      else seen.set(key, s.id);
    }
  }
  return out;
}
