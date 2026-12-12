import { useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Loader2, Upload } from "lucide-react";
import { useEditor } from "@/stores/editor";
import { useApp } from "@/stores/app";
import { TopBar } from "./TopBar";
import { LeftPanel } from "./LeftPanel";
import { Preview } from "@/features/player/Preview";
import { Inspector } from "@/features/inspector/Inspector";
import { Timeline } from "@/features/timeline/Timeline";
import { ExportDialog } from "@/features/export/ExportDialog";
import { cn } from "@/lib/utils";

const VIDEO_EXT = /\.(mp4|mov|mkv|m4v)$/i;

export function Editor({ projectId }: { projectId: string }) {
  const load = useEditor((s) => s.load);
  const loading = useEditor((s) => s.loading);
  const project = useEditor((s) => s.project);
  const showLeft = useEditor((s) => s.showLeft);
  const showRight = useEditor((s) => s.showRight);
  const showTimeline = useEditor((s) => s.showTimeline);
  const exportOpen = useApp((s) => s.exportOpen);
  const setExportOpen = useApp((s) => s.setExportOpen);
  const [fileOver, setFileOver] = useState(false);
  const [timelineH, setTimelineH] = useState(300);

  useEffect(() => {
    void load(projectId);
    return () => useEditor.getState().reset();
  }, [projectId, load]);


  // Finder → window file drop (native Tauri event).
  useEffect(() => {
    const p = getCurrentWebview().onDragDropEvent((e) => {
      const t = e.payload.type;
      if (t === "enter") setFileOver(e.payload.paths.some((x) => VIDEO_EXT.test(x)));
      else if (t === "leave") setFileOver(false);
      else if (t === "drop") {
        setFileOver(false);
        const vids = e.payload.paths.filter((x) => VIDEO_EXT.test(x));
        if (vids.length) void useEditor.getState().importPaths(vids);
      }
    });
    return () => void p.then((off) => off());
  }, []);

  const startResize = (e: React.PointerEvent) => {
    const y0 = e.clientY, h0 = timelineH;
    const move = (ev: PointerEvent) => setTimelineH(Math.max(180, Math.min(window.innerHeight - 320, h0 - (ev.clientY - y0))));
    const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  if (!project) {
    return <div className="grid h-full place-items-center text-muted">{loading ? <Loader2 className="size-6 animate-spin" /> : "Project not found"}</div>;
  }

  return (
    <div className="flex h-full flex-col">
      <TopBar />
      <div className="flex min-h-0 flex-1">
        {showLeft && <LeftPanel />}
        <div className="flex min-w-0 flex-1 flex-col">
          <Preview />
        </div>
        {showRight && <Inspector />}
      </div>
      {showTimeline && <>
        <div onPointerDown={startResize} className="group relative h-1 shrink-0 cursor-row-resize bg-border transition-colors hover:bg-accent/60">
          <span className="absolute left-1/2 top-1/2 h-0.5 w-8 -translate-x-1/2 -translate-y-1/2 rounded-full bg-border-strong group-hover:bg-white/70" />
        </div>
        <div style={{ height: timelineH }} className="shrink-0">
          <Timeline />
        </div>
      </>}
      <ExportDialog open={exportOpen} onOpenChange={setExportOpen} />
      <div className={cn("pointer-events-none fixed inset-0 z-[90] grid place-items-center bg-accent/10 opacity-0 transition-opacity", fileOver && "opacity-100")}>
        <div className="flex flex-col items-center gap-2 rounded-2xl border-2 border-dashed border-accent bg-panel/90 px-12 py-10 text-sm">
          <Upload className="size-8 text-accent" />
          <div className="font-medium">Drop recorded parts to import</div>
          <div className="text-xs text-muted">Files are referenced in place — never copied or modified</div>
        </div>
      </div>
    </div>
  );
}
