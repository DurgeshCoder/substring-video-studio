import { BookOpen, Bot, ClipboardCheck, Film, Keyboard, Layers, Sparkles, TextQuote } from "lucide-react";
import { Tip } from "@/components/ui/tooltip";
import type { ShortcutId } from "@/lib/shortcuts";
import type { ReactNode } from "react";
import { useEditor, type LeftTab } from "@/stores/editor";
import { cn } from "@/lib/utils";
import { MediaPanel } from "@/features/media/MediaPanel";
import { OverlaysPanel } from "@/features/overlays/OverlaysPanel";
import { TransitionsPanel } from "@/features/transitions/TransitionsPanel";
import { ReviewPanel } from "@/features/review/ReviewPanel";
import { ChaptersPanel } from "@/features/chapters/ChaptersPanel";
import { TranscriptPanel } from "@/features/transcript/TranscriptPanel";
import { AiPanel } from "@/features/ai/AiPanel";
import { ResizeHandleClass, usePanelWidth } from "@/hooks/usePanelWidth";

const TABS: { id: LeftTab; label: string; hint: string; icon: ReactNode; k?: ShortcutId }[] = [
  { id: "media", label: "Media", hint: "Media bin — recorded parts", icon: <Film />, k: "tabMedia" },
  { id: "overlays", label: "Overlays", hint: "Library — text and image overlays", icon: <Layers />, k: "tabLibrary" },
  { id: "transitions", label: "Effects", hint: "Transitions, fades and animations", icon: <Sparkles />, k: "tabTransitions" },
  { id: "transcript", label: "Text", hint: "Transcript — search, cut words, correct, captions", icon: <TextQuote /> },
  { id: "review", label: "Review", hint: "Trim, pause, filler, repeat and retake suggestions", icon: <ClipboardCheck /> },
  { id: "chapters", label: "Chapters", hint: "Chapters of the edited lecture — rename, copy for YouTube", icon: <BookOpen /> },
  { id: "ai", label: "AI", hint: "AI assistant — titles, description, quiz, fumble review", icon: <Bot /> },
];

export function LeftPanel() {
  const tab = useEditor((s) => s.leftTab);
  const setTab = useEditor((s) => s.setLeftTab);
  const pending = useEditor((s) => s.suggestions.filter((x) => x.status === "pending").length);
  const panel = usePanelWidth("left", 360, 280, 560, "right");
  return (
    <aside className="relative flex shrink-0 border-r border-border bg-panel" style={{ width: panel.width }}>
      <div role="separator" aria-label="Resize tools panel" title="Drag to resize · double-click to reset" onPointerDown={panel.onPointerDown} onDoubleClick={panel.reset} className={ResizeHandleClass("right")}>
        <div className="mx-auto h-full w-px bg-transparent transition-colors group-hover:bg-accent" />
      </div>
      <nav className="flex w-[60px] shrink-0 flex-col items-center gap-0.5 border-r border-border bg-panel-2 py-2">
        {TABS.map((t) => (
          <Tip key={t.id} content={t.hint} k={t.k} side="right">
            <button onClick={() => setTab(t.id)}
              className={cn("relative flex w-[52px] flex-col items-center gap-1 rounded-md py-2 text-[10px] text-muted transition-colors hover:bg-hover hover:text-fg [&_svg]:size-[18px]",
                tab === t.id && "bg-raised text-fg before:absolute before:-left-1 before:top-2 before:bottom-2 before:w-0.5 before:rounded-full before:bg-accent")}>
              {t.icon}
              {t.label}
              {t.id === "review" && pending > 0 && <span className="absolute right-1 top-1 grid min-w-3.5 place-items-center rounded-full bg-review px-1 text-[9px] font-bold text-black">{pending}</span>}
            </button>
          </Tip>
        ))}
        <div className="flex-1" />
        <Tip content="Keyboard shortcuts" k="shortcuts" side="right">
          <button onClick={() => useEditor.getState().setShortcutsOpen(true)} className="rounded-md p-2 text-faint hover:bg-hover hover:text-fg [&_svg]:size-4" aria-label="Keyboard shortcuts"><Keyboard /></button>
        </Tip>
      </nav>
      <div className="min-w-0 flex-1 overflow-y-auto">
        {tab === "media" && <MediaPanel />}
        {tab === "overlays" && <OverlaysPanel />}
        {tab === "transitions" && <TransitionsPanel />}
        {tab === "review" && <ReviewPanel />}
        {tab === "chapters" && <ChaptersPanel />}
        {tab === "transcript" && <TranscriptPanel />}
        {tab === "ai" && <AiPanel />}
      </div>
    </aside>
  );
}
