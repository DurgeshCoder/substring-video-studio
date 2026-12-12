import { useEffect } from "react";
import { useApp } from "@/stores/app";
import { useEditor } from "@/stores/editor";
import { deleteSelection, splitAtPlayhead } from "@/features/timeline/actions";
import { jumpBoundary } from "@/features/player/Transport";

function typing(e: KeyboardEvent) {
  const t = e.target as HTMLElement | null;
  return !!t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
}

/** Editor keyboard shortcuts (UI_DESIGN §8). */
export function useShortcuts() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (typing(e) || document.querySelector("[role=dialog]")) return;
      const s = useEditor.getState();
      const mod = e.metaKey || e.ctrlKey;
      const fps = (() => {
        const first = s.snapshot?.timeline.parts[0];
        const a = first ? s.assets.find((x) => x.id === first.assetId) : undefined;
        return a && a.info.fpsDen ? a.info.fpsNum / a.info.fpsDen : 30;
      })();
      const k = e.key;
      let handled = true;
      if (mod && k.toLowerCase() === "z") void (e.shiftKey ? s.redo() : s.undo());
      else if (mod && k.toLowerCase() === "e") useApp.getState().setExportOpen(true);
      else if (mod && k.toLowerCase() === "b") void splitAtPlayhead();
      else if (mod) handled = false;
      else if (k === " ") s.setPlaying(!s.playing);
      else if (k === "ArrowLeft") s.setPlayhead(s.playheadUs - (e.shiftKey ? 1e6 : 1e6 / fps));
      else if (k === "ArrowRight") s.setPlayhead(s.playheadUs + (e.shiftKey ? 1e6 : 1e6 / fps));
      else if (k === "ArrowUp") jumpBoundary(-1);
      else if (k === "ArrowDown") jumpBoundary(1);
      else if (k === "Home") s.setPlayhead(0);
      else if (k === "End") s.setPlayhead(s.snapshot?.layout.totalUs ?? 0);
      else if (k === "s" || k === "S") void splitAtPlayhead();
      else if (k === "Delete" || k === "Backspace") void deleteSelection();
      else if (k === "v" || k === "V") s.setTool("select");
      else if (k === "b" || k === "B") s.setTool("blade");
      else if (k === "n" || k === "N") s.setSnapping(!s.snapping);
      else if (k === "i" || k === "I") s.setInOut(s.playheadUs, s.outUs !== null && s.outUs > s.playheadUs ? s.outUs : null);
      else if (k === "o" || k === "O") s.setInOut(s.inUs !== null && s.inUs < s.playheadUs ? s.inUs : null, s.playheadUs);
      else if (k === "x" || k === "X") s.setInOut(null, null);
      else if (k === "=" || k === "+") s.setZoom(s.pxPerSec * 1.5);
      else if (k === "-" || k === "_") s.setZoom(s.pxPerSec / 1.5);
      else if (k === "Escape") { s.setSelection(null); s.setSourceMode(null); }
      else handled = false;
      if (handled) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
