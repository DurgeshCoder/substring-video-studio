import { ClipboardCheck, Film, Layers, Sparkles } from "lucide-react";
import type { ReactNode } from "react";
import { useEditor, type LeftTab } from "@/stores/editor";
import { cn } from "@/lib/utils";
import { MediaPanel } from "@/features/media/MediaPanel";
import { OverlaysPanel } from "@/features/overlays/OverlaysPanel";
import { TransitionsPanel } from "@/features/transitions/TransitionsPanel";
import { ReviewPanel } from "@/features/review/ReviewPanel";

const TABS: { id: LeftTab; label: string; icon: ReactNode }[] = [
  { id: "media", label: "Media", icon: <Film /> },
  { id: "overlays", label: "Overlays", icon: <Layers /> },
  { id: "transitions", label: "Transitions", icon: <Sparkles /> },
  { id: "review", label: "Review", icon: <ClipboardCheck /> },
];

export function LeftPanel() {
  const tab = useEditor((s) => s.leftTab);
  const setTab = useEditor((s) => s.setLeftTab);
  const pending = useEditor((s) => s.suggestions.filter((x) => x.status === "pending").length);
  return (
    <aside className="flex w-[300px] shrink-0 border-r border-border bg-panel">
      <nav className="flex w-14 shrink-0 flex-col items-center gap-1 border-r border-border py-2">
        {TABS.map((t) => (
          <button key={t.id} onClick={() => setTab(t.id)}
            className={cn("relative flex w-12 flex-col items-center gap-1 rounded-md py-2 text-[10px] text-muted transition-colors hover:bg-hover hover:text-fg [&_svg]:size-[18px]", tab === t.id && "bg-raised text-fg")}>
            {t.icon}
            {t.label}
            {t.id === "review" && pending > 0 && <span className="absolute right-1 top-1 grid min-w-3.5 place-items-center rounded-full bg-review px-1 text-[9px] font-bold text-black">{pending}</span>}
          </button>
        ))}
      </nav>
      <div className="min-w-0 flex-1 overflow-y-auto">
        {tab === "media" && <MediaPanel />}
        {tab === "overlays" && <OverlaysPanel />}
        {tab === "transitions" && <TransitionsPanel />}
        {tab === "review" && <ReviewPanel />}
      </div>
    </aside>
  );
}
