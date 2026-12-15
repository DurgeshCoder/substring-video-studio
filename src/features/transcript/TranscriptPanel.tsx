import { memo, useEffect, useMemo, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { AudioLines, Captions, Loader2, RefreshCw, Scissors, Search, Settings2, X } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Badge, Input, SectionTitle, Segmented } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { api } from "@/ipc/api";
import type { CueStyle, Segment, Transcript, Word } from "@/ipc/types";
import { activeWord, outputTimes, searchSegments, shown, wordSpan } from "@/lib/transcript";
import { cn, errorMessage } from "@/lib/utils";
import { useApp } from "@/stores/app";
import { useEditor } from "@/stores/editor";
import { useTranscripts } from "@/stores/transcript";

type Times = ({ startUs: number; endUs: number } | null)[];

const WordView = memo(function WordView({ w, i, time, active, selected, editing, onEdit, assetId }: {
  w: Word; i: number; time: Times[number]; active: boolean; selected: boolean; editing: boolean; onEdit: (id: string | null) => void; assetId: string;
}) {
  const [v, setV] = useState(shown(w));
  if (editing) {
    const done = (commit: boolean) => {
      onEdit(null);
      if (commit && v.trim() !== shown(w)) void useTranscripts.getState().correct(assetId, w.id, v);
    };
    return (
      <input autoFocus value={v} maxLength={64} aria-label="Correct word" onChange={(e) => setV(e.target.value)} onBlur={() => done(true)}
        onKeyDown={(e) => { if (e.key === "Enter") done(true); if (e.key === "Escape") done(false); e.stopPropagation(); }}
        className="mx-0.5 w-24 rounded border border-accent bg-bg px-1 text-[12px]" />
    );
  }
  const cut = !w.unsupported && !time;
  return (
    <span
      data-i={i}
      title={w.unsupported ? "Heard over silence — probably not real speech (excluded from captions and edits)" : w.corrected ? `Corrected (heard “${w.text}”)` : w.p < 0.5 ? "Low confidence — double-click to correct" : undefined}
      onClick={(e) => {
        if (w.unsupported) return;
        useTranscripts.getState().select(assetId, w.id, e.shiftKey);
        if (time && !e.shiftKey) useEditor.getState().setPlayhead(time.startUs);
      }}
      onDoubleClick={() => !w.unsupported && onEdit(w.id)}
      className={cn(
        "cursor-pointer rounded-sm px-[1px] hover:bg-hover",
        active && "bg-accent/30 text-fg",
        selected && "bg-remove/25 text-fg",
        cut && "text-faint line-through",
        w.unsupported && "cursor-default italic text-faint/60",
        w.corrected && "underline decoration-keep/60 decoration-dotted",
        !w.unsupported && w.p < 0.5 && !w.corrected && "underline decoration-review/60 decoration-wavy",
      )}>
      {shown(w)}
    </span>
  );
});

const SegmentView = memo(function SegmentView({ t, s, times, active, sel, hit }: { t: Transcript; s: Segment; times: Times; active: string | null; sel: Set<string> | null; hit: boolean }) {
  const [editing, setEditing] = useState<string | null>(null);
  const start = times.slice(s.firstWord, s.endWord).find(Boolean);
  return (
    <p className={cn("rounded px-1 py-1 text-[12.5px] leading-relaxed text-muted", hit && "bg-review/10")}>
      <span className="mr-1.5 select-none font-mono text-[10px] text-faint">{start ? stamp(start.startUs) : "cut"}</span>
      {t.words.slice(s.firstWord, s.endWord).map((w, k) => {
        const i = s.firstWord + k;
        return (
          <span key={w.id}>
            {k > 0 && !/^[,.!?;:।॥)]/.test(shown(w)) && " "}
            <WordView w={w} i={i} time={times[i]} active={active === w.id} selected={!!sel?.has(w.id)} editing={editing === w.id} onEdit={setEditing} assetId={t.assetId} />
          </span>
        );
      })}
    </p>
  );
});

function stamp(us: number) {
  const s = Math.floor(us / 1e6);
  return s >= 3600 ? `${Math.floor(s / 3600)}:${String(Math.floor(s / 60) % 60).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}` : `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

function PartTranscript({ t, name, query }: { t: Transcript; name: string; query: string }) {
  const layout = useEditor((s) => s.snapshot?.layout);
  const playhead = useEditor((s) => s.playheadUs);
  const selection = useTranscripts((s) => s.selection);
  const times = useMemo(() => (layout ? outputTimes(layout, t) : []), [layout, t]);
  const active = useMemo(() => activeWord(t, times, playhead), [t, times, playhead]);
  const sel = useMemo(() => (selection?.assetId === t.assetId ? new Set(wordSpan(t, selection.anchor, selection.end)) : null), [selection, t]);
  const hits = useMemo(() => searchSegments(t, query), [t, query]);
  const segs = query.trim() ? t.segments.filter((s) => hits.has(s.id)) : t.segments;
  const kept = times.filter(Boolean).length;
  return (
    <section className="px-2 pb-2">
      <div className="sticky top-0 z-10 flex items-center gap-1.5 bg-panel px-1 py-1.5">
        <span className="min-w-0 flex-1 truncate text-[11px] font-medium">{name}</span>
        <Badge>{t.language || "?"}</Badge>
        {t.wordTiming === "dtw" ? <Badge tone="keep">word timing</Badge> : <Tip content="Word times are estimated; cut points may be less precise"><span><Badge tone="review">approx. timing</Badge></span></Tip>}
      </div>
      <div className="px-1 pb-1 text-[10px] text-faint">{kept} of {t.words.filter((w) => !w.unsupported).length} words on the timeline</div>
      {segs.length === 0 ? <p className="px-1 text-xs text-faint">{query ? "No matches." : "No speech found."}</p>
        : segs.map((s) => {
            const a = active && t.words.slice(s.firstWord, s.endWord).some((w) => w.id === active) ? active : null;
            return <SegmentView key={s.id} t={t} s={s} times={times} active={a} sel={sel} hit={hits.has(s.id)} />;
          })}
      {t.notes.map((n) => <p key={n} className="px-1 pt-1 text-[10px] text-faint">{n}</p>)}
    </section>
  );
}

function SelectionBar() {
  const selection = useTranscripts((s) => s.selection);
  const transcripts = useTranscripts((s) => s.transcripts);
  if (!selection) return null;
  const t = transcripts[selection.assetId];
  const ids = t ? wordSpan(t, selection.anchor, selection.end) : [];
  const text = t ? t.words.filter((w) => ids.includes(w.id)).map(shown).join(" ") : "";
  return (
    <div className="sticky top-0 z-20 mx-2 mb-2 rounded-md border border-remove/40 bg-raised p-2 shadow-lg">
      <div className="line-clamp-2 text-[11px] text-muted">“{text}”</div>
      <div className="mt-1.5 flex items-center gap-1.5">
        <span className="flex-1 text-[10px] text-faint">{ids.length} word(s) · shift-click to extend</span>
        <Button size="sm" variant="ghost" onClick={() => useTranscripts.getState().clearSelection()}><X /> Clear</Button>
        <Button size="sm" variant="danger" disabled={ids.length === 0} onClick={() => void useTranscripts.getState().cut(selection.assetId, ids)}><Scissors /> Cut</Button>
      </div>
    </div>
  );
}

function CaptionExport() {
  const project = useEditor((s) => s.project);
  const [lines, setLines] = useState<"short" | "long">("long");
  const style: CueStyle = { maxChars: lines === "short" ? 42 : 84, maxUs: 6_000_000, perWord: false };
  const run = async (format: "srt" | "vtt") => {
    if (!project) return;
    const dest = await save({ title: `Save ${format.toUpperCase()} captions`, defaultPath: `${project.name}.${format}`, filters: [{ name: format.toUpperCase(), extensions: [format] }] });
    if (typeof dest !== "string") return;
    try {
      // The OS save dialog already asked before replacing an existing file.
      const p = await api.exportCaptions(project.id, dest, format, style, true);
      toast.success(`Captions saved: ${p}`);
    } catch (e) {
      toast.error(errorMessage(e));
    }
  };
  return (
    <div className="mx-3 mt-2 rounded-lg border border-border bg-raised/50 p-2.5">
      <div className="flex items-center gap-1.5 text-[12px] font-medium"><Captions className="size-3.5" /> Captions</div>
      <p className="mt-1 text-[11px] text-faint">Timed to the edited lecture: cut words are left out and times follow every trim and speed-up. Corrections you make here are used.</p>
      <div className="mt-2"><Segmented value={lines} onChange={setLines} options={[{ value: "long", label: "2 lines × 42" }, { value: "short", label: "1 line" }]} /></div>
      <div className="mt-2 flex gap-1.5">
        <Button size="sm" variant="secondary" onClick={() => void run("srt")}>Save .srt</Button>
        <Button size="sm" variant="secondary" onClick={() => void run("vtt")}>Save .vtt</Button>
      </div>
    </div>
  );
}

export function TranscriptPanel() {
  const project = useEditor((s) => s.project);
  const assets = useEditor((s) => s.assets);
  const { transcripts, engine, load, checkEngine, transcribe } = useTranscripts();
  const running = useApp((s) => Object.values(s.jobs).some((j) => j.kind === "transcription" && j.projectId === project?.id && (j.status === "queued" || j.status === "running")));
  const go = useApp((s) => s.go);
  const [query, setQuery] = useState("");

  useEffect(() => {
    void checkEngine();
  }, [checkEngine]);
  useEffect(() => {
    if (project) void load(project.id);
  }, [project, load]);

  const ordered = [...assets].sort((a, b) => a.partOrder - b.partOrder);
  const missing = ordered.filter((a) => !transcripts[a.id] && !a.missing);
  const have = ordered.filter((a) => transcripts[a.id]);

  return (
    <div className="pb-4">
      <SectionTitle action={have.length > 0 && (
        <Tip content="Transcribe every part again (after changing language, vocabulary or model)">
          <Button size="sm" variant="ghost" disabled={running || !engine?.ok} onClick={() => void transcribe(ordered.map((a) => a.id), true)}><RefreshCw /> Redo</Button>
        </Tip>
      )}>Transcript</SectionTitle>

      {engine && !engine.ok && (
        <div className="mx-3 mb-2 rounded-md border border-review/40 bg-review/10 p-2 text-[11px] text-review">
          {engine.message}
          <button className="mt-1 flex items-center gap-1 text-accent hover:underline" onClick={() => go("settings")}><Settings2 className="size-3" /> Transcription settings</button>
        </div>
      )}

      {missing.length > 0 && (
        <div className="mx-3 mb-2 rounded-lg border border-border bg-raised/50 p-2.5">
          <p className="text-[11px] text-muted">Speech recognition runs on this computer (whisper.cpp); nothing is uploaded. About 1–3 minutes per 10 minutes of lecture.</p>
          <Button variant="primary" size="sm" className="mt-2 w-full" disabled={running || !engine?.ok} onClick={() => void transcribe(missing.map((a) => a.id), false)}>
            {running ? <Loader2 className="animate-spin" /> : <AudioLines />} {running ? "Transcribing…" : `Transcribe ${missing.length} part${missing.length === 1 ? "" : "s"}`}
          </Button>
        </div>
      )}

      {have.length > 0 && (
        <>
          <div className="relative mx-3 mb-2">
            <Search className="pointer-events-none absolute left-2 top-1/2 size-3.5 -translate-y-1/2 text-faint" />
            <Input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Search the transcript" className="h-7 pl-7 text-[12px]" />
          </div>
          <p className="px-3 pb-2 text-[10px] text-faint">Click a word to jump there · shift-click to select a run and cut it · double-click to correct spelling. <span className="text-review">Wavy</span> = low confidence, <span className="line-through">struck</span> = cut.</p>
          <SelectionBar />
          {have.map((a) => <PartTranscript key={a.id} t={transcripts[a.id]} name={a.displayName} query={query} />)}
          <CaptionExport />
        </>
      )}
      {have.length === 0 && missing.length === 0 && <p className="px-3 text-xs text-faint">Import parts first.</p>}
    </div>
  );
}
