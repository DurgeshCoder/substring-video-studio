import type { Protection, Suggestion } from "@/ipc/types";

/** Mirrors backend policy::overlapping (half-open ranges, same asset). The backend enforces it; the UI only explains it. */
export function protectionFor(s: Pick<Suggestion, "assetId" | "startUs" | "endUs">, prots: Protection[]): Protection | undefined {
  return prots.find((p) => p.assetId === s.assetId && p.startUs < s.endUs && s.startUs < p.endUs);
}
