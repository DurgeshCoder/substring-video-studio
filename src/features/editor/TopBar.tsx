import {
  BookOpen, Bot, Gauge, Music, ChevronLeft, ClipboardCheck, Copy, Film, Keyboard, ListChecks, Monitor, Moon, PanelBottom, PanelLeft, PanelRight,
  Redo2, Scissors, Settings, Share, Sparkles, Sun, TextQuote, Trash2, Undo2, Upload, ZoomIn, ZoomOut,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Tip } from "@/components/ui/tooltip";
import { Menu, MenuItem, MenuLabel, MenuSeparator, MenuSub } from "@/components/ui/menu";
import { useApp } from "@/stores/app";
import { PREVIEW_RATES, useEditor, type LeftTab } from "@/stores/editor";
import { cn, duration } from "@/lib/utils";
import { runCommand } from "./commands";
import { ThemeToggle } from "@/components/ThemeToggle";
import { asTheme } from "@/lib/appearance";

const run = (id: Parameters<typeof runCommand>[0]) => () => void runCommand(id);

/** File / Edit / View / Help: every editor operation with its shortcut, so nothing has to be memorised. */
function Menus() {
  const snapshot = useEditor((s) => s.snapshot);
  const showLeft = useEditor((s) => s.showLeft);
  const showRight = useEditor((s) => s.showRight);
  const showTimeline = useEditor((s) => s.showTimeline);
  const snapping = useEditor((s) => s.snapping);
  const tool = useEditor((s) => s.tool);
  const selection = useEditor((s) => s.selection);
  const clipboard = useEditor((s) => s.clipboard);
  const setLeftTab = useEditor((s) => s.setLeftTab);
  const settings = useApp((s) => s.settings);
  const setTheme = useApp((s) => s.setTheme);
  const theme = asTheme(settings?.general.theme);
  const zoom = Math.round((settings?.general.uiScale ?? 1) * 100);
  const previewRate = useEditor((s) => s.previewRate);
  const setPreviewRate = useEditor((s) => s.setPreviewRate);
  const hasParts = (snapshot?.timeline.parts.length ?? 0) > 0;
  const overlaySel = selection?.type === "overlay";
  const tab = (t: LeftTab) => () => { if (!showLeft) useEditor.getState().togglePanel("left"); setLeftTab(t); };

  return (
    <nav className="no-drag flex items-center">
      <Menu label="File">
        <MenuItem icon={<Upload />} k="importMedia" onSelect={run("importMedia")}>Import recorded parts…</MenuItem>
        <MenuItem icon={<Film />} k="addClip" disabled={!hasParts} onSelect={run("addClip")}>Add video clip…</MenuItem>
        <MenuItem icon={<Music />} k="addMusic" disabled={!hasParts} onSelect={run("addMusic")}>Add audio (music, sound)…</MenuItem>
        <MenuItem icon={<Share />} k="export" disabled={!hasParts} onSelect={run("export")}>Export video…</MenuItem>
        <MenuSeparator />
        <MenuItem k="newProject" onSelect={run("newProject")}>New lecture</MenuItem>
        <MenuItem k="home" onSelect={run("home")}>All lectures</MenuItem>
        <MenuSeparator />
        <MenuItem icon={<Settings />} k="settings" onSelect={run("settings")}>Settings…</MenuItem>
      </Menu>
      <Menu label="Edit">
        <MenuItem icon={<Undo2 />} k="undo" disabled={!snapshot?.canUndo} onSelect={run("undo")}>Undo{snapshot?.canUndo ? ` ${snapshot.label}` : ""}</MenuItem>
        <MenuItem icon={<Redo2 />} k="redo" disabled={!snapshot?.canRedo} onSelect={run("redo")}>Redo</MenuItem>
        <MenuSeparator />
        <MenuItem icon={<Scissors />} k="split" disabled={!hasParts} onSelect={run("split")}>Split at playhead</MenuItem>
        <MenuItem icon={<Trash2 />} k="delete" disabled={!selection} onSelect={run("delete")}>Delete selection</MenuItem>
        <MenuSeparator />
        <MenuLabel>Overlays</MenuLabel>
        <MenuItem k="copy" disabled={!overlaySel} onSelect={run("copy")}>Copy</MenuItem>
        <MenuItem k="cut" disabled={!overlaySel} onSelect={run("cut")}>Cut</MenuItem>
        <MenuItem k="paste" disabled={!clipboard} onSelect={run("paste")}>Paste at playhead</MenuItem>
        <MenuItem icon={<Copy />} k="duplicate" disabled={!overlaySel && selection?.type !== "part"} onSelect={run("duplicate")}>Duplicate</MenuItem>
        <MenuItem k="addAnnotation" disabled={!hasParts} onSelect={run("addAnnotation")}>Add text callout at playhead</MenuItem>
        <MenuItem k="addTransition" disabled={(snapshot?.layout.joins.length ?? 0) === 0} onSelect={run("addTransition")}>Add transition at nearest join</MenuItem>
        <MenuSeparator />
        <MenuLabel>Range</MenuLabel>
        <MenuItem k="markIn" disabled={!hasParts} onSelect={run("markIn")}>Mark In</MenuItem>
        <MenuItem k="markOut" disabled={!hasParts} onSelect={run("markOut")}>Mark Out</MenuItem>
        <MenuItem k="clearInOut" onSelect={run("clearInOut")}>Clear In / Out</MenuItem>
        <MenuSeparator />
        <MenuItem k="selectTool" checked={tool === "select"} onSelect={run("selectTool")}>Select tool</MenuItem>
        <MenuItem k="bladeTool" checked={tool === "blade"} onSelect={run("bladeTool")}>Blade tool</MenuItem>
        <MenuItem k="snapping" checked={snapping} onSelect={run("snapping")}>Snapping</MenuItem>
      </Menu>
      <Menu label="Review">
        <MenuItem icon={<Sparkles />} onSelect={tab("review")}>Auto Edit & suggestions</MenuItem>
        <MenuItem icon={<TextQuote />} onSelect={tab("transcript")}>Transcript & captions</MenuItem>
        <MenuItem icon={<BookOpen />} onSelect={tab("chapters")}>Chapters</MenuItem>
        <MenuItem icon={<Bot />} onSelect={tab("ai")}>AI: title, description, timestamps</MenuItem>
        <MenuSeparator />
        <MenuItem icon={<Film />} k="tabMedia" onSelect={tab("media")}>Media</MenuItem>
        <MenuItem k="tabLibrary" onSelect={tab("overlays")}>Overlays</MenuItem>
        <MenuItem k="tabTransitions" onSelect={tab("transitions")}>Transitions & fades</MenuItem>
      </Menu>
      <Menu label="View">
        <MenuItem icon={<PanelLeft />} k="toolsPanel" checked={showLeft} onSelect={run("toolsPanel")}>Tools panel</MenuItem>
        <MenuItem icon={<PanelRight />} k="propertiesPanel" checked={showRight} onSelect={run("propertiesPanel")}>Properties panel</MenuItem>
        <MenuItem icon={<PanelBottom />} k="timelinePanel" checked={showTimeline} onSelect={run("timelinePanel")}>Timeline</MenuItem>
        <MenuSeparator />
        <MenuSub label={`Preview speed · ${previewRate}×`} icon={<Gauge />}>
          {PREVIEW_RATES.map((r) => <MenuItem key={r} checked={previewRate === r} onSelect={() => setPreviewRate(r)}>{r === 1 ? "Normal (1×)" : `${r}×`}</MenuItem>)}
          <MenuSeparator />
          <MenuItem k="previewFaster" onSelect={run("previewFaster")}>Faster</MenuItem>
          <MenuItem k="previewSlower" onSelect={run("previewSlower")}>Slower</MenuItem>
        </MenuSub>
        <MenuSeparator />
        <MenuLabel>Timeline</MenuLabel>
        <MenuItem icon={<ZoomIn />} k="zoomIn" onSelect={run("zoomIn")}>Zoom in</MenuItem>
        <MenuItem icon={<ZoomOut />} k="zoomOut" onSelect={run("zoomOut")}>Zoom out</MenuItem>
        <MenuItem k="zoomFit" onSelect={run("zoomFit")}>Fit whole lecture</MenuItem>
        <MenuItem k="zoomSelection" onSelect={run("zoomSelection")}>Zoom to In / Out</MenuItem>
        <MenuSeparator />
        <MenuLabel>Interface · {zoom}%</MenuLabel>
        <MenuItem k="uiZoomIn" onSelect={run("uiZoomIn")}>Bigger</MenuItem>
        <MenuItem k="uiZoomOut" onSelect={run("uiZoomOut")}>Smaller</MenuItem>
        <MenuItem k="uiZoomReset" onSelect={run("uiZoomReset")}>Actual size</MenuItem>
        <MenuSub label="Theme" icon={<Sun />}>
          <MenuItem icon={<Moon />} checked={theme === "dark"} onSelect={() => setTheme("dark")}>Dark</MenuItem>
          <MenuItem icon={<Sun />} checked={theme === "light"} onSelect={() => setTheme("light")}>Light</MenuItem>
          <MenuItem icon={<Monitor />} checked={theme === "system"} onSelect={() => setTheme("system")}>Same as system</MenuItem>
        </MenuSub>
        <MenuItem k="fullScreen" onSelect={run("fullScreen")}>Full screen</MenuItem>
      </Menu>
      <Menu label="Help">
        <MenuItem icon={<Keyboard />} k="shortcuts" onSelect={run("shortcuts")}>Keyboard shortcuts</MenuItem>
      </Menu>
    </nav>
  );
}

export function TopBar() {
  const project = useEditor((s) => s.project);
  const snapshot = useEditor((s) => s.snapshot);
  const undo = useEditor((s) => s.undo);
  const redo = useEditor((s) => s.redo);
  const togglePanel = useEditor((s) => s.togglePanel);
  const showLeft = useEditor((s) => s.showLeft);
  const showRight = useEditor((s) => s.showRight);
  const showTimeline = useEditor((s) => s.showTimeline);
  const pending = useEditor((s) => s.suggestions.filter((x) => x.status === "pending").length);
  const analyzing = useEditor((s) => s.assets.some((a) => a.analysisStatus === "pending" || a.analysisStatus === "running"));
  const setLeftTab = useEditor((s) => s.setLeftTab);
  const jobs = useApp((s) => s.jobs);
  const running = Object.values(jobs).filter((j) => j.status === "running" || j.status === "queued" || j.status === "validating").length;
  const { closeProject, setExportOpen, setJobsOpen } = useApp.getState();
  const hasParts = (snapshot?.timeline.parts.length ?? 0) > 0;
  const openReview = () => { if (!showLeft) togglePanel("left"); setLeftTab("review"); };

  return (
    <header data-tauri-drag-region className="flex h-11 shrink-0 items-center gap-1 border-b border-border bg-panel pl-(--titlebar-inset) pr-2">
      <Tip content="All lectures" k="home"><Button variant="ghost" size="icon-sm" onClick={closeProject} aria-label="All lectures"><ChevronLeft /></Button></Tip>
      <div data-tauri-drag-region className="mr-1 flex min-w-0 items-baseline gap-2">
        <span className="max-w-[260px] truncate text-[13px] font-semibold">{project?.name}</span>
        <span className="shrink-0 font-mono text-[11px] tabular-nums text-faint">{duration(snapshot?.layout.totalUs ?? 0)}</span>
      </div>
      <div className="mx-1 h-4 w-px bg-border" />
      <Menus />
      <div data-tauri-drag-region className="flex-1" />

      {analyzing ? (
        <span className="mr-1 flex items-center gap-1.5 rounded-full bg-accent/10 px-2.5 py-1 text-[11px] text-accent"><span className="size-1.5 animate-pulse rounded-full bg-accent" />Analyzing…</span>
      ) : pending > 0 ? (
        <button onClick={openReview} className="no-drag mr-1 flex items-center gap-1.5 rounded-full bg-review/12 px-2.5 py-1 text-[11px] font-medium text-review hover:bg-review/20">
          <ClipboardCheck className="size-3.5" />{pending} to review
        </button>
      ) : null}

      <Tip content={snapshot?.canUndo ? `Undo: ${snapshot.label}` : "Nothing to undo"} k="undo"><Button variant="ghost" size="icon-sm" aria-label="Undo" disabled={!snapshot?.canUndo} onClick={() => void undo()}><Undo2 /></Button></Tip>
      <Tip content="Redo" k="redo"><Button variant="ghost" size="icon-sm" aria-label="Redo" disabled={!snapshot?.canRedo} onClick={() => void redo()}><Redo2 /></Button></Tip>
      <div className="mx-1 h-4 w-px bg-border" />
      <Tip content="Tools panel" k="toolsPanel"><Button variant="ghost" size="icon-sm" aria-label="Tools panel" className={cn(showLeft && "bg-hover text-fg")} onClick={() => togglePanel("left")}><PanelLeft /></Button></Tip>
      <Tip content="Timeline" k="timelinePanel"><Button variant="ghost" size="icon-sm" aria-label="Timeline" className={cn(showTimeline && "bg-hover text-fg")} onClick={() => togglePanel("timeline")}><PanelBottom /></Button></Tip>
      <Tip content="Properties panel" k="propertiesPanel"><Button variant="ghost" size="icon-sm" aria-label="Properties panel" className={cn(showRight && "bg-hover text-fg")} onClick={() => togglePanel("right")}><PanelRight /></Button></Tip>
      <div className="mx-1 h-4 w-px bg-border" />
      <ThemeToggle />
      <Tip content="Background jobs">
        <Button variant="ghost" size="icon-sm" aria-label="Background jobs" className="relative" onClick={() => setJobsOpen(true)}>
          <ListChecks />
          {running > 0 && <span className="absolute -right-0.5 -top-0.5 grid size-3.5 place-items-center rounded-full bg-accent text-[9px] font-bold text-white">{running}</span>}
        </Button>
      </Tip>
      <Tip content="Export video" k="export"><Button variant="primary" size="sm" className="ml-1" disabled={!hasParts} onClick={() => setExportOpen(true)}><Share /> Export</Button></Tip>
    </header>
  );
}
