import { useState } from "react";
import { CheckCheck, Loader2, Sparkles, Wand2, X } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/controls";
import { api } from "@/ipc/api";
import type { AutoStep, Suggestion } from "@/ipc/types";
import { cn, duration, errorMessage } from "@/lib/utils";
import { protectionFor } from "@/lib/protection";
import { useApp } from "@/stores/app";
import { useAutoEdit } from "@/stores/autoEdit";
import { useEditor } from "@/stores/editor";

const STEP_LABEL: Record<AutoStep["step"], string> = {
  analysis: "Silent start/end and pauses",
  transcription: "Transcript, fillers and retakes",
  content: "Title, description, tags, timestamps",
  fumbles: "AI fumble check",
};

/** Pending, unprotected edits the creator can approve together. */
export function approvable(suggestions: Suggestion[], protections: ReturnType<typeof useEditor.getState>["protections"]) {
  return suggestions.filter((s) => s.status === "pending" && !protectionFor(s, protections));
}

/**
 * One click runs every analysis step; nothing changes the video until the
 * creator approves (here all at once, or one by one below).
 */
export function AutoEditCard() {
  const project = useEditor((s) => s.project);
  const suggestions = useEditor((s) => s.suggestions);
  const protections = useEditor((s) => s.protections);
  const approve = useEditor((s) => s.approvePauses);
  const setLeftTab = useEditor((s) => s.setLeftTab);
  const jobs = useApp((s) => s.jobs);
  const steps = useAutoEdit((s) => (project ? s.results[project.id] : undefined));
  const [aiFumbles, setAiFumbles] = useState(false);
  const [confirm, setConfirm] = useState(false);
  if (!project) return null;
  const job = Object.values(jobs)
    .filter((j) => j.kind === "auto_edit" && j.projectId === project.id)
    .sort((a, b) => b.createdAt.localeCompare(a.createdAt))[0];
  const running = job && (job.status === "queued" || job.status === "running");
  const open = approvable(suggestions, protections);
  const removeUs = open.reduce((n, s) => n + (s.endUs - s.startUs), 0);

  const start = async () => {
    try {
      await api.startAutoEdit(project.id, { aiFumbles });
      toast("Auto Edit started. You can keep working; results appear here.");
    } catch (e) {
      toast.error(errorMessage(e));
    }
  };

  return (
    <div className="rounded-lg border border-accent/40 bg-accent/5 p-3">
      <div className="flex items-center gap-2 text-[13px] font-medium"><Sparkles className="size-4 text-accent" /> Auto Edit</div>
      <p className="mt-1 text-[11px] text-muted">
        Finds silent starts/ends, pauses, fillers and retakes, and writes the YouTube title, description, tags and timestamps.
        Nothing changes in your video until you approve.
      </p>
      <label className="mt-2 flex items-center justify-between text-[11px] text-muted">
        <span>Also ask AI to find fumbled takes</span>
        <Switch checked={aiFumbles} onChange={setAiFumbles} disabled={!!running} />
      </label>
      <Button variant="primary" size="sm" className="mt-2 w-full" disabled={!!running} onClick={() => void start()}>
        {running ? <Loader2 className="animate-spin" /> : <Wand2 />} {running ? "Working…" : steps ? "Run Auto Edit again" : "Run Auto Edit"}
      </Button>
      {running && (
        <div className="mt-2">
          <div className="truncate text-[11px] text-muted">{job.stage}</div>
          <div className="mt-1 h-1 overflow-hidden rounded bg-hover"><div className="h-full bg-accent transition-all" style={{ width: `${Math.round((job.progress ?? 0) * 100)}%` }} /></div>
          <Button size="sm" variant="ghost" className="mt-1" onClick={() => void api.cancelJob(job.id)}><X /> Cancel</Button>
        </div>
      )}
      {steps && !running && (
        <ul className="mt-2 space-y-1 text-[11px]">
          {steps.map((s) => (
            <li key={s.step} className="flex gap-1.5">
              <span className={cn("mt-1 size-1.5 shrink-0 rounded-full", s.status === "done" ? "bg-keep" : s.status === "skipped" ? "bg-review" : "bg-remove")} />
              <span><b className="font-medium text-fg">{STEP_LABEL[s.step]}</b> <span className="text-muted">— {s.message}</span></span>
            </li>
          ))}
        </ul>
      )}
      {!running && open.length > 0 && (
        <Button size="sm" variant={confirm ? "danger" : "success"} className="mt-3 w-full" onBlur={() => setConfirm(false)}
          onClick={() => {
            if (!confirm) { setConfirm(true); return; }
            setConfirm(false);
            void approve(open.map((s) => s.id));
          }}>
          <CheckCheck /> {confirm ? `Click again: apply ${open.length} edits (${duration(removeUs, true)})` : `Approve all ${open.length} edits below…`}
        </Button>
      )}
      {steps?.some((s) => s.step === "content" && s.status === "done") && (
        <Button size="sm" variant="secondary" className="mt-2 w-full" onClick={() => setLeftTab("ai")}>Open YouTube publish kit</Button>
      )}
    </div>
  );
}
