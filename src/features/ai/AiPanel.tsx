import { useCallback, useEffect, useState } from "react";
import { BookOpen, Bot, Copy, Loader2, Save, Settings2, Sparkles, Wand2 } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Badge, SectionTitle } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { api } from "@/ipc/api";
import type { AiStatus, ChapterView, ContentPack } from "@/ipc/types";
import { cn, errorMessage } from "@/lib/utils";
import { useApp } from "@/stores/app";
import { useEditor } from "@/stores/editor";

const copy = (text: string, what: string) =>
  navigator.clipboard.writeText(text).then(() => toast.success(`${what} copied`), (e) => toast.error(errorMessage(e)));

function Area({ value, onChange, rows = 4, label }: { value: string; onChange: (v: string) => void; rows?: number; label: string }) {
  return (
    <textarea aria-label={label} value={value} rows={rows} onChange={(e) => onChange(e.target.value)}
      className="w-full resize-y rounded-md border border-border bg-bg p-2 text-[12px] leading-relaxed text-fg focus:border-accent focus:outline-none" />
  );
}

function Block({ title, children, onCopy }: { title: string; children: React.ReactNode; onCopy?: () => void }) {
  return (
    <div className="mx-3 mt-3">
      <div className="mb-1 flex items-center justify-between">
        <span className="text-[11px] font-semibold uppercase tracking-wider text-faint">{title}</span>
        {onCopy && <Button size="sm" variant="ghost" onClick={onCopy}><Copy /> Copy</Button>}
      </div>
      {children}
    </div>
  );
}

/** YouTube description = description + chapter list (the chapter times come from the edited timeline). */
/** Timestamps only from approved topic chapters (what is taught), never part file names. */
function topicChapters(ch: ChapterView | null) {
  return !!ch && ch.chapters.length > 0 && ch.chapters.every((c) => c.origin === "topic");
}

function youtubeDescription(c: ContentPack, ch: ChapterView | null) {
  return [c.description, ch?.youtubeOk && topicChapters(ch) ? ch.youtubeText : "", c.tags.length ? c.tags.map((t) => `#${t.replace(/\s+/g, "")}`).slice(0, 3).join(" ") : ""].filter(Boolean).join("\n\n");
}

/** 00:00 / 1:02:03, like the backend's YouTube text. */
export function ytStamp(us: number, hours: boolean) {
  const s = Math.max(0, Math.floor(us / 1e6));
  const p = (n: number) => String(n).padStart(2, "0");
  return hours ? `${Math.floor(s / 3600)}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}` : `${p(Math.floor(s / 60))}:${p(s % 60)}`;
}

/** True when every proposed topic is already on the timeline. */
function topicsApplied(c: ContentPack, markIds: string[]) {
  return c.topics.length > 0 && c.topics.every((t) => markIds.includes(t.id));
}

export function AiPanel() {
  const project = useEditor((s) => s.project);
  const seq = useEditor((s) => s.snapshot?.seq);
  const go = useApp((s) => s.go);
  const jobs = useApp((s) => s.jobs);
  const running = Object.values(jobs).some((j) => j.kind === "ai" && j.projectId === project?.id && (j.status === "queued" || j.status === "running"));
  const [status, setStatus] = useState<AiStatus | null>(null);
  const [content, setContent] = useState<ContentPack | null>(null);
  const [dirty, setDirty] = useState(false);
  const [pick, setPick] = useState(0);
  const [chapters, setChapters] = useState<ChapterView | null>(null);
  const markIds = useEditor((s) => (s.snapshot?.timeline.chapterMarks ?? []).map((m) => m.id).join(","));
  useEffect(() => {
    if (!project || seq === undefined) return;
    api.getChapters(project.id).then(setChapters, () => setChapters(null));
  }, [project, seq]);

  const reload = useCallback(async () => {
    if (!project) return;
    try {
      setStatus(await api.aiStatus());
      setContent(await api.getAiContent(project.id));
      setDirty(false);
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }, [project]);
  useEffect(() => { void reload(); }, [reload]);
  // Reload when an AI job for this project finishes.
  const lastAi = Object.values(jobs).filter((j) => j.kind === "ai" && j.projectId === project?.id).map((j) => `${j.id}:${j.status}`).join(",");
  useEffect(() => { if (!running) void reload(); }, [lastAi, running, reload]);

  if (!project) return null;
  const start = async (task: "content" | "fumbles") => {
    try {
      await api.startAiTask(project.id, task);
      toast(task === "content" ? "Writing titles, description and quiz…" : "Looking for fumbles to review…");
    } catch (e) {
      toast.error(errorMessage(e));
    }
  };
  const patch = (p: Partial<ContentPack>) => { if (content) { setContent({ ...content, ...p }); setDirty(true); } };
  const saveEdits = async () => {
    if (!content) return;
    try {
      setContent(await api.saveAiContent(project.id, content));
      setDirty(false);
      toast.success("Saved");
    } catch (e) {
      toast.error(errorMessage(e));
    }
  };

  return (
    <div className="pb-6">
      <SectionTitle action={<Button size="sm" variant="ghost" onClick={() => go("settings")}><Settings2 /> Setup</Button>}>AI assistant</SectionTitle>
      <div className={cn("mx-3 rounded-md border p-2 text-[11px]", status?.ready ? "border-border bg-raised/50 text-muted" : "border-review/40 bg-review/10 text-review")}>
        <div className="flex items-center gap-1.5">
          <Bot className="size-3.5" />
          <span className="font-medium">{status?.provider === "none" || !status ? "Off" : `${status.provider} · ${status.model}`}</span>
          {status?.cloud ? <Badge tone="review">cloud</Badge> : status?.provider === "ollama" ? <Badge tone="keep">local</Badge> : null}
        </div>
        <div className="mt-1">{status?.message}</div>
        {status && status.spentUsd > 0 && <div className="mt-1 text-faint">Spent so far (estimate): ${status.spentUsd.toFixed(3)}</div>}
      </div>

      <div className="mx-3 mt-3 grid gap-2">
        <Tip content="Titles, YouTube description, tags, summary, learning outcomes, quiz and chapter titles from the transcript">
          <Button variant="primary" size="sm" disabled={!status?.ready || running} onClick={() => void start("content")}>
            {running ? <Loader2 className="animate-spin" /> : <Sparkles />} Write titles, description & quiz
          </Button>
        </Tip>
        <Tip content="Adds review-only suggestions to the Review tab. Nothing is cut until you approve each one.">
          <Button variant="secondary" size="sm" disabled={!status?.ready || running} onClick={() => void start("fumbles")}><Wand2 /> Find fumbles & retakes</Button>
        </Tip>
        <p className="text-[10px] text-faint">Uses the transcript text only (Transcript tab first). AI output is a draft: check facts, quiz answers and tags before publishing.</p>
      </div>

      {content && (
        <>
          <div className="mx-3 mt-4 flex items-center gap-2 border-t border-border pt-3">
            <span className="flex-1 text-[10px] text-faint">Draft by {content.model} · {new Date(content.generatedAt).toLocaleString()}</span>
            <Button size="sm" variant={dirty ? "primary" : "ghost"} disabled={!dirty} onClick={() => void saveEdits()}><Save /> Save edits</Button>
          </div>
          <PublishKit content={content} chapters={chapters} pick={Math.min(pick, Math.max(0, content.titles.length - 1))} />
          <Block title={`Chapters & timestamps${content.topics.length ? ` (${content.topics.length} topics found)` : ""}`}>
            {chapters && topicChapters(chapters) && (
              <pre className="whitespace-pre-wrap rounded-md border border-border bg-bg p-2 font-mono text-[11px] leading-relaxed text-muted">{chapters.youtubeText}</pre>
            )}
            {content.topics.length === 0 && <p className="text-[11px] text-muted">No topics found yet. Run “Write titles, description & quiz” (or Auto Edit) to make timestamps from what is taught.</p>}
            {content.topics.length > 0 && !topicsApplied(content, markIds.split(",")) && (
              <>
                <div className="mt-2 text-[11px] text-muted">AI found these new topics (times are from your transcript):</div>
                <ul className="mt-1 space-y-0.5 text-[12px]">
                  {content.topics.map((t) => <li key={t.id} className="flex gap-2"><span className="w-12 shrink-0 font-mono text-faint">{ytStamp(t.startUs, (chapters?.totalUs ?? 0) >= 3.6e9)}</span><span>{t.title}</span></li>)}
                </ul>
              </>
            )}
            {chapters && !chapters.youtubeOk && <p className="mt-1 text-[10px] text-review">{chapters.notes[chapters.notes.length - 1]}</p>}
            {content.topics.length > 0 && (
              <Button size="sm" variant={topicsApplied(content, markIds.split(",")) ? "ghost" : "success"} className="mt-2" disabled={dirty || seq === undefined} onClick={async () => {
                try {
                  const s = await api.applyAiChapterTitles(project.id, seq!);
                  useEditor.setState({ snapshot: s });
                  toast.success("AI chapters applied. Undo (⌘Z) reverts them.");
                } catch (e) { toast.error(errorMessage(e)); }
              }}><BookOpen /> {topicsApplied(content, markIds.split(",")) ? "Apply AI chapters again" : "Approve these chapters"}</Button>
            )}
            {dirty && <p className="mt-1 text-[10px] text-faint">Save your edits first.</p>}
          </Block>
          <Block title="Title options">
            <div className="space-y-1">
              {content.titles.map((t, i) => (
                <div key={i} className="flex items-center gap-1">
                  <input type="radio" name="yt-title" aria-label={`Use title ${i + 1}`} checked={i === pick} onChange={() => setPick(i)} className="accent-[var(--color-accent)]" />
                  <input value={t} maxLength={100} aria-label={`Title ${i + 1}`} onChange={(e) => patch({ titles: content.titles.map((x, j) => (j === i ? e.target.value : x)) })}
                    className="h-7 min-w-0 flex-1 rounded-md border border-border bg-bg px-2 text-[12px] focus:border-accent focus:outline-none" />
                  <span className={cn("w-6 text-right text-[9px] tabular-nums", t.length > 70 ? "text-review" : "text-faint")}>{t.length}</span>
                  <button aria-label="Copy title" className="rounded p-1 text-faint hover:bg-hover hover:text-fg [&_svg]:size-3.5" onClick={() => void copy(t, "Title")}><Copy /></button>
                </div>
              ))}
            </div>
          </Block>
          <Block title="YouTube description" onCopy={() => void copy(youtubeDescription(content, chapters), "Description with chapters")}>
            <Area label="Description" rows={7} value={content.description} onChange={(v) => patch({ description: v })} />
            <p className="mt-1 text-[10px] text-faint">Copy adds the chapter timestamps of the edited lecture.</p>
          </Block>
          <Block title="Tags" onCopy={() => void copy(content.tags.join(", "), "Tags")}>
            <Area label="Tags" rows={2} value={content.tags.join(", ")} onChange={(v) => patch({ tags: v.split(",").map((x) => x.trim()).filter(Boolean) })} />
          </Block>
          <Block title="Summary" onCopy={() => void copy(content.summary, "Summary")}>
            <Area label="Summary" rows={4} value={content.summary} onChange={(v) => patch({ summary: v })} />
          </Block>
          <Block title="Learning outcomes" onCopy={() => void copy(content.learningOutcomes.map((x) => `• ${x}`).join("\n"), "Outcomes")}>
            <Area label="Learning outcomes" rows={5} value={content.learningOutcomes.join("\n")} onChange={(v) => patch({ learningOutcomes: v.split("\n").filter((x) => x.trim()) })} />
          </Block>
          {content.quiz.length > 0 && (
            <Block title={`Quiz (${content.quiz.length})`} onCopy={() => void copy(content.quiz.map((q, i) => `${i + 1}. ${q.question}\n${q.options.map((o, j) => `   ${String.fromCharCode(65 + j)}) ${o}`).join("\n")}\n   Answer: ${String.fromCharCode(65 + q.answerIndex)} — ${q.explanation}`).join("\n\n"), "Quiz")}>
              <ol className="space-y-2 text-[12px]">
                {content.quiz.map((q, i) => (
                  <li key={i} className="rounded-md border border-border p-2">
                    <div className="font-medium">{i + 1}. {q.question}</div>
                    <ul className="mt-1 space-y-0.5">
                      {q.options.map((o, j) => <li key={j} className={cn("text-muted", j === q.answerIndex && "text-keep")}>{String.fromCharCode(65 + j)}) {o}</li>)}
                    </ul>
                    {q.explanation && <div className="mt-1 text-[11px] text-faint">{q.explanation}</div>}
                  </li>
                ))}
              </ol>
            </Block>
          )}
        </>
      )}
    </div>
  );
}

/** Everything YouTube asks for, ready to paste: title, description with timestamps, tags. */
function PublishKit({ content, chapters, pick }: { content: ContentPack; chapters: ChapterView | null; pick: number }) {
  const title = content.titles[pick] ?? "";
  const description = youtubeDescription(content, chapters);
  const tags = content.tags.join(", ");
  const all = `TITLE\n${title}\n\nDESCRIPTION\n${description}\n\nTAGS\n${tags}`;
  return (
    <div className="mx-3 mt-3 rounded-lg border border-keep/40 bg-keep/5 p-2.5">
      <div className="flex items-center justify-between">
        <span className="text-[12px] font-medium">YouTube publish kit</span>
        <Button size="sm" variant="success" onClick={() => void copy(all, "Title, description and tags")}><Copy /> Copy all</Button>
      </div>
      <div className="mt-2 space-y-1.5 text-[11px]">
        <Row label="Title" value={title} onCopy={() => void copy(title, "Title")} />
        <Row label="Description + timestamps" value={`${description.slice(0, 140)}${description.length > 140 ? "…" : ""}`} onCopy={() => void copy(description, "Description with timestamps")} />
        <Row label="Tags" value={`${content.tags.length} tags · ${tags.length}/500 characters`} warn={tags.length > 500} onCopy={() => void copy(tags, "Tags")} />
      </div>
      {chapters && !topicChapters(chapters) && <p className="mt-1.5 text-[10px] text-review">Timestamps are left out until you approve the topic chapters below (made from what is taught, not from part names).</p>}
      {chapters && topicChapters(chapters) && !chapters.youtubeOk && <p className="mt-1.5 text-[10px] text-review">Timestamps are left out: YouTube needs at least 3 chapters, each 10 s or longer.</p>}
      <p className="mt-1.5 text-[10px] text-faint">Pick the title below. Timestamps follow the edited video, so copy after your edits are approved.</p>
    </div>
  );
}

function Row({ label, value, onCopy, warn }: { label: string; value: string; onCopy: () => void; warn?: boolean }) {
  return (
    <div className="flex items-start gap-1.5">
      <div className="min-w-0 flex-1">
        <div className="text-[10px] uppercase tracking-wider text-faint">{label}</div>
        <div className={cn("break-words", warn ? "text-review" : "text-fg")}>{value || "—"}</div>
      </div>
      <button aria-label={`Copy ${label}`} className="rounded p-1 text-faint hover:bg-hover hover:text-fg [&_svg]:size-3.5" onClick={onCopy}><Copy /></button>
    </div>
  );
}
