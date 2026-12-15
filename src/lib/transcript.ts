import type { Layout, Transcript, Word } from "@/ipc/types";
import { sourceToOutput } from "@/features/player/mix";

export const shown = (w: Word) => w.corrected ?? w.text;

/** Output time of a word on the edited timeline, or null when it was cut (same rule as the backend captions). */
export function wordOutput(layout: Layout, assetId: string, w: Word): { startUs: number; endUs: number } | null {
  const mid = (w.startUs + w.endUs) / 2;
  const p = layout.parts.find((q) => q.assetId === assetId && mid >= q.sourceInUs && mid < q.sourceOutUs);
  if (!p) return null;
  return { startUs: sourceToOutput(p, Math.max(w.startUs, p.sourceInUs)), endUs: sourceToOutput(p, Math.min(w.endUs, p.sourceOutUs)) };
}

/** Per transcript: output times for every word (null = cut), computed once per layout. */
export function outputTimes(layout: Layout, t: Transcript): ({ startUs: number; endUs: number } | null)[] {
  return t.words.map((w) => (w.unsupported ? null : wordOutput(layout, t.assetId, w)));
}

/** Id of the word being spoken at output time `us` (binary search over words that are kept). */
export function activeWord(t: Transcript, times: ({ startUs: number; endUs: number } | null)[], us: number): string | null {
  let lo = 0, hi = t.words.length - 1, best = -1;
  while (lo <= hi) {
    const m = (lo + hi) >> 1;
    // Find the nearest kept word at or before m.
    let k = m;
    while (k >= lo && !times[k]) k--;
    if (k < lo) { lo = m + 1; continue; }
    if (times[k]!.startUs <= us) { best = k; lo = m + 1; } else hi = k - 1;
  }
  return best >= 0 && us < times[best]!.endUs + 150_000 ? t.words[best].id : null;
}

/** Contiguous word ids between two clicked words (inclusive, either order), spoken words only. */
export function wordSpan(t: Transcript, a: string, b: string): string[] {
  const i = t.words.findIndex((w) => w.id === a);
  const j = t.words.findIndex((w) => w.id === b);
  if (i < 0 || j < 0) return [];
  const [lo, hi] = i <= j ? [i, j] : [j, i];
  return t.words.slice(lo, hi + 1).filter((w) => !w.unsupported).map((w) => w.id);
}

/** Case-insensitive search over shown text; returns matching segment ids. */
export function searchSegments(t: Transcript, q: string): Set<string> {
  const needle = q.trim().toLowerCase();
  const out = new Set<string>();
  if (!needle) return out;
  for (const s of t.segments) {
    const text = t.words.slice(s.firstWord, s.endWord).map(shown).join(" ").toLowerCase();
    if (text.includes(needle)) out.add(s.id);
  }
  return out;
}
