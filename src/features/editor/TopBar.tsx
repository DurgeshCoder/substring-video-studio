import { ChevronLeft, Clapperboard, Keyboard, ListChecks, PanelLeft, PanelRight, Redo2, Settings, Share, Undo2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Tip } from "@/components/ui/tooltip";
import { useApp } from "@/stores/app";
import { useEditor } from "@/stores/editor";
import { cn, duration } from "@/lib/utils";

export function TopBar() {
  const project = useEditor((s) => s.project);
  const snapshot = useEditor((s) => s.snapshot);
  const undo = useEditor((s) => s.undo);
  const redo = useEditor((s) => s.redo);
  const togglePanel = useEditor((s) => s.togglePanel);
  const showLeft = useEditor((s) => s.showLeft);
  const showRight = useEditor((s) => s.showRight);
  const pending = useEditor((s) => s.suggestions.filter((x) => x.status === "pending").length);
  const analyzing = useEditor((s) => s.assets.some((a) => a.analysisStatus === "pending" || a.analysisStatus === "running"));
  const jobs = useApp((s) => s.jobs);
  const running = Object.values(jobs).filter((j) => j.status === "running" || j.status === "queued" || j.status === "validating").length;
  const { closeProject, go, setExportOpen, setJobsOpen } = useApp.getState();
  const hasParts = (snapshot?.timeline.parts.length ?? 0) > 0;

  return (
    <header data-tauri-drag-region className="flex h-12 shrink-0 items-center gap-2 border-b border-border bg-panel pl-[var(--titlebar-inset)] pr-3">
      <Tip content="All lectures" k="home"><Button variant="ghost" size="icon-sm" onClick={closeProject}><ChevronLeft /></Button></Tip>
      <Clapperboard className="size-4 text-accent" />
      <div data-tauri-drag-region className="min-w-0">
        <div className="truncate text-[13px] font-semibold">{project?.name}</div>
      </div>
      <div data-tauri-drag-region className="ml-2 flex items-center gap-2 text-[11px] text-muted">
        <span className="tabular-nums">{duration(snapshot?.layout.totalUs ?? 0)}</span>
        {analyzing && <span className="flex items-center gap-1 text-accent"><span className="size-1.5 animate-pulse rounded-full bg-accent" />Analyzing edges…</span>}
        {!analyzing && pending > 0 && <span className="text-review">{pending} trim suggestion{pending > 1 ? "s" : ""} to review</span>}
        {snapshot && <span className="text-faint">· rev {snapshot.seq} · {snapshot.label}</span>}
      </div>
      <div data-tauri-drag-region className="flex-1" />
      <Tip content="Undo" k="undo"><Button variant="ghost" size="icon-sm" disabled={!snapshot?.canUndo} onClick={() => void undo()}><Undo2 /></Button></Tip>
      <Tip content="Redo" k="redo"><Button variant="ghost" size="icon-sm" disabled={!snapshot?.canRedo} onClick={() => void redo()}><Redo2 /></Button></Tip>
      <div className="mx-1 h-5 w-px bg-border" />
      <Tip content="Tools panel" k="toolsPanel"><Button variant="ghost" size="icon-sm" className={cn(showLeft && "text-fg")} onClick={() => togglePanel("left")}><PanelLeft /></Button></Tip>
      <Tip content="Properties panel" k="propertiesPanel"><Button variant="ghost" size="icon-sm" className={cn(showRight && "text-fg")} onClick={() => togglePanel("right")}><PanelRight /></Button></Tip>
      <Tip content="Background jobs">
        <Button variant="ghost" size="icon-sm" className="relative" onClick={() => setJobsOpen(true)}>
          <ListChecks />
          {running > 0 && <span className="absolute -right-0.5 -top-0.5 grid size-3.5 place-items-center rounded-full bg-accent text-[9px] font-bold text-white">{running}</span>}
        </Button>
      </Tip>
      <Tip content="Keyboard shortcuts (Camtasia keys)" k="shortcuts"><Button variant="ghost" size="icon-sm" onClick={() => useEditor.getState().setShortcutsOpen(true)}><Keyboard /></Button></Tip>
      <Tip content="Settings" k="settings"><Button variant="ghost" size="icon-sm" onClick={() => go("settings")}><Settings /></Button></Tip>
      <Tip content="Export video" k="export"><Button variant="primary" size="sm" disabled={!hasParts} onClick={() => setExportOpen(true)}><Share /> Export</Button></Tip>
    </header>
  );
}
