import { useCallback, useState } from "react";

/**
 * A side panel width the creator can drag (remembered between sessions).
 * `side` says which edge the handle is on: "right" for the left panel.
 */
export function usePanelWidth(key: string, initial: number, min: number, max: number, side: "left" | "right") {
  const [w, setW] = useState(() => {
    const v = Number(localStorage.getItem(`lcwd.panel.${key}`));
    return Number.isFinite(v) && v >= min && v <= max ? v : initial;
  });
  const onPointerDown = useCallback((e: React.PointerEvent) => {
    e.preventDefault();
    const x0 = e.clientX, w0 = w;
    let last = w0;
    const move = (ev: PointerEvent) => {
      last = Math.max(min, Math.min(max, w0 + (side === "right" ? ev.clientX - x0 : x0 - ev.clientX)));
      setW(last);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      localStorage.setItem(`lcwd.panel.${key}`, String(last));
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }, [w, key, min, max, side]);
  const reset = useCallback(() => { setW(initial); localStorage.removeItem(`lcwd.panel.${key}`); }, [initial, key]);
  return { width: w, onPointerDown, reset };
}

/** The thin drag strip on a panel edge (double-click resets the width). */
export function ResizeHandleClass(side: "left" | "right") {
  return `group absolute inset-y-0 z-20 w-1.5 cursor-col-resize ${side === "right" ? "-right-[3px]" : "-left-[3px]"}`;
}
