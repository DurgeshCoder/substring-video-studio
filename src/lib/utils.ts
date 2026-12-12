import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export const US = 1_000_000;

/** HH:MM:SS:FF timecode at the given frame rate. */
export function timecode(us: number, fps = 30): string {
  const neg = us < 0;
  const totalFrames = Math.floor((Math.abs(us) / US) * fps + 1e-6);
  const f = totalFrames % Math.round(fps);
  const s = Math.floor(totalFrames / Math.round(fps));
  const hh = Math.floor(s / 3600);
  const mm = Math.floor((s % 3600) / 60);
  const ss = s % 60;
  const p = (n: number) => String(n).padStart(2, "0");
  return `${neg ? "-" : ""}${p(hh)}:${p(mm)}:${p(ss)}:${p(f)}`;
}

/** Short human duration: 1:23:45, 12:05, 0:42, 1.3s */
export function duration(us: number, precise = false): string {
  const s = us / US;
  if (precise && s < 60) return `${s.toFixed(2)}s`;
  const t = Math.round(s);
  const h = Math.floor(t / 3600);
  const m = Math.floor((t % 3600) / 60);
  const sec = t % 60;
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${String(sec).padStart(2, "0")}` : `${m}:${String(sec).padStart(2, "0")}`;
}

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const u = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(v < 10 ? 1 : 0)} ${u[i]}`;
}

export function clamp(v: number, lo: number, hi: number) {
  return Math.min(hi, Math.max(lo, v));
}

export function uid(): string {
  return crypto.randomUUID();
}

/** Parses "HH:MM:SS:FF", "MM:SS", "SS.s" into microseconds (null if invalid). */
export function parseTimecode(text: string, fps = 30): number | null {
  const t = text.trim();
  if (!t) return null;
  if (/^\d+(\.\d+)?$/.test(t)) return Math.round(parseFloat(t) * US);
  const parts = t.split(":").map((x) => Number(x));
  if (parts.some((x) => Number.isNaN(x))) return null;
  if (parts.length < 2 || parts.length > 4) return null;
  const [h, m, s, f] =
    parts.length === 4 ? parts : parts.length === 3 ? [...parts, 0] : [0, parts[0], parts[1], 0];
  return Math.round(((h * 3600 + m * 60 + s) + f / fps) * US);
}

export function errorMessage(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return String(e);
}
