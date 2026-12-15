import { useEffect, useState } from "react";
import { CheckCircle2, Copy, Info, RotateCcw } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input, SectionTitle } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { api } from "@/ipc/api";
import type { Chapter, ChapterView } from "@/ipc/types";
import { errorMessage } from "@/lib/utils";
import { useEditor } from "@/stores/editor";

/** "07:53" or "1:02:05" — same format as the YouTube text the backend writes. */
export function chapterStamp(us: number, hours: boolean) {
  const s = Math.floor(Math.max(0, us) / 1e6);
  const mm = String(Math.floor(s / 60) % 60).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return hours ? `${Math.floor(s / 3600)}:${mm}:${ss}` : `${String(Math.floor(s / 60)).padStart(2, "0")}:${ss}`;
}

function TitleInput({ ch }: { ch: Chapter }) {
  const edit = useEditor((s) => s.edit);
  const [v, setV] = useState(ch.title);
  useEffect(() => setV(ch.title), [ch.title]);
  const commit = () => {
    const next = v.trim();
    if (next !== ch.title) void edit({ type: "setChapterTitle", key: ch.key, title: next });
  };
  return (
    <Input value={v} maxLength={100} aria-label="Chapter title" className="h-7 flex-1 text-[12px]"
      onChange={(e) => setV(e.target.value)} onBlur={commit}
      onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); if (e.key === "Escape") { setV(ch.title); (e.target as HTMLInputElement).blur(); } }} />
  );
}

export function ChaptersPanel() {
  const project = useEditor((s) => s.project);
  const seq = useEditor((s) => s.snapshot?.seq);
  const assets = useEditor((s) => s.assets);
  const setPlayhead = useEditor((s) => s.setPlayhead);
  const edit = useEditor((s) => s.edit);
  const [view, setView] = useState<ChapterView | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (!project) return;
    let live = true;
    api.getChapters(project.id).then((v) => { if (live) { setView(v); setErr(null); } }).catch((e) => live && setErr(errorMessage(e)));
    return () => { live = false; };
  }, [project, seq, assets]);

  if (err) return <p className="p-3 text-xs text-remove">{err}</p>;
  if (!view) return <p className="p-3 text-xs text-faint">Loading chapters…</p>;
  const hours = view.totalUs >= 3_600_000_000;

  return (
    <div className="pb-4">
      <SectionTitle action={
        <Tip content="Copy “00:00 Title” lines for the YouTube description">
          <Button size="sm" variant="ghost" disabled={view.chapters.length === 0} onClick={() => {
            navigator.clipboard.writeText(view.youtubeText).then(() => toast.success("Chapters copied"), (e) => toast.error(errorMessage(e)));
          }}><Copy /> Copy</Button>
        </Tip>
      }>Chapters</SectionTitle>
      <p className="px-3 pb-2 text-[11px] text-faint">One chapter per recorded part, plus chapter markers saved in the recording. Times follow your edits (trims, cuts, speed-ups). Click a time to jump there.</p>
      {view.chapters.length === 0 ? (
        <p className="px-3 text-xs text-faint">Import parts to get chapters.</p>
      ) : (
        <ol className="space-y-1 px-3">
          {view.chapters.map((c) => (
            <li key={c.key} className="flex items-center gap-1.5">
              <button className="w-14 shrink-0 rounded px-1 py-1 text-left font-mono text-[11px] tabular-nums text-accent hover:bg-hover" onClick={() => setPlayhead(c.startUs)}>
                {chapterStamp(c.startUs, hours)}
              </button>
              <TitleInput ch={c} />
              {c.renamed ? (
                <Tip content="Use the generated title again">
                  <button aria-label="Reset title" className="rounded p-1 text-faint hover:bg-hover hover:text-fg [&_svg]:size-3.5" onClick={() => void edit({ type: "setChapterTitle", key: c.key, title: "" })}><RotateCcw /></button>
                </Tip>
              ) : <span className="w-[22px] shrink-0 text-center text-[9px] uppercase text-faint" title={c.origin === "part" ? "From a part's file name" : c.origin === "topic" ? "Topic found by AI (approved)" : "From a recording marker"}>{c.origin === "part" ? "P" : c.origin === "topic" ? "T" : "M"}</span>}
            </li>
          ))}
        </ol>
      )}
      <div className="mx-3 mt-3 space-y-1.5">
        {view.chapters.length > 0 && (view.youtubeOk
          ? <div className="flex items-center gap-1.5 text-[11px] text-keep"><CheckCircle2 className="size-3.5" /> Ready for YouTube chapters</div>
          : null)}
        {view.notes.map((n) => (
          <div key={n} className="flex items-start gap-1.5 text-[11px] text-faint"><Info className="mt-0.5 size-3 shrink-0" />{n}</div>
        ))}
      </div>
    </div>
  );
}
