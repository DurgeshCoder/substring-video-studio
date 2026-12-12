/**
 * Minimal pointer-based drag and drop for the overlay library. Pointer events
 * work identically in the Tauri webview on every platform (HTML5 DnD conflicts
 * with native file-drop on some hosts).
 */
import { create } from "zustand";

export type DragPayload = { kind: "textTemplate"; templateId: string; label: string } | { kind: "image"; path: string; label: string };

interface DndStore {
  payload: DragPayload | null;
  x: number;
  y: number;
  start: (p: DragPayload, x: number, y: number) => void;
  move: (x: number, y: number) => void;
  end: () => void;
}

export const useDnd = create<DndStore>((set) => ({
  payload: null, x: 0, y: 0,
  start: (payload, x, y) => set({ payload, x, y }),
  move: (x, y) => set({ x, y }),
  end: () => set({ payload: null }),
}));

type DropHandler = (p: DragPayload, clientX: number, clientY: number, el: HTMLElement) => void;
const handlers = new Map<string, DropHandler>();

export function registerDrop(zone: string, h: DropHandler) {
  handlers.set(zone, h);
  return () => {
    if (handlers.get(zone) === h) handlers.delete(zone);
  };
}

/** Begin a drag from a pointerdown; resolves the drop zone via data-drop on pointerup. */
export function beginDrag(e: React.PointerEvent, payload: DragPayload) {
  const sx = e.clientX, sy = e.clientY;
  let started = false;
  const onMove = (ev: PointerEvent) => {
    if (!started && Math.hypot(ev.clientX - sx, ev.clientY - sy) > 4) {
      started = true;
      useDnd.getState().start(payload, ev.clientX, ev.clientY);
    }
    if (started) useDnd.getState().move(ev.clientX, ev.clientY);
  };
  const onUp = (ev: PointerEvent) => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    if (!started) return;
    useDnd.getState().end();
    const el = (document.elementFromPoint(ev.clientX, ev.clientY) as HTMLElement | null)?.closest<HTMLElement>("[data-drop]");
    const zone = el?.dataset.drop;
    if (el && zone) handlers.get(zone)?.(payload, ev.clientX, ev.clientY, el);
  };
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
}
