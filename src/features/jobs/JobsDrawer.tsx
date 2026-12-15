import * as D from "@radix-ui/react-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { CheckCircle2, FolderOpen, Loader2, X, XCircle, CircleSlash } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/ipc/api";
import type { Job } from "@/ipc/types";
import { useApp } from "@/stores/app";

function Icon({ j }: { j: Job }) {
  if (j.status === "succeeded") return <CheckCircle2 className="size-4 text-keep" />;
  if (j.status === "failed" || j.status === "interrupted") return <XCircle className="size-4 text-remove" />;
  if (j.status === "cancelled") return <CircleSlash className="size-4 text-faint" />;
  return <Loader2 className="size-4 animate-spin text-accent" />;
}

const JOB_LABEL: Record<string, string> = { analysis: "Analysis", export: "Export", transcription: "Transcription", ai: "AI assistant", auto_edit: "Auto Edit" };

export function JobsDrawer() {
  const open = useApp((s) => s.jobsOpen);
  const setOpen = useApp((s) => s.setJobsOpen);
  const jobs = Object.values(useApp((s) => s.jobs)).sort((a, b) => b.createdAt.localeCompare(a.createdAt)).slice(0, 50);
  return (
    <D.Root open={open} onOpenChange={setOpen}>
      <D.Portal>
        <D.Overlay className="fixed inset-0 z-40 bg-black/30" />
        <D.Content className="fixed bottom-0 right-0 top-0 z-50 flex w-[380px] flex-col border-l border-border-strong bg-panel shadow-2xl">
          <div className="flex items-center justify-between border-b border-border px-4 py-3">
            <D.Title className="text-sm font-semibold">Background jobs</D.Title>
            <D.Description className="sr-only">Analysis and export progress</D.Description>
            <D.Close className="rounded p-1 text-muted hover:bg-hover hover:text-fg" aria-label="Close"><X className="size-4" /></D.Close>
          </div>
          <div className="min-h-0 flex-1 space-y-2 overflow-y-auto p-3">
            {jobs.length === 0 && <div className="py-10 text-center text-xs text-faint">No jobs yet</div>}
            {jobs.map((j) => {
              const running = j.status === "running" || j.status === "queued" || j.status === "validating";
              return (
                <div key={j.id} className="rounded-lg border border-border bg-raised/50 p-3">
                  <div className="flex items-center gap-2">
                    <Icon j={j} />
                    <span className="text-[13px] font-medium">{JOB_LABEL[j.kind] ?? j.kind}</span>
                    <span className="text-[11px] text-faint">{j.status}</span>
                    <span className="flex-1" />
                    <span className="text-[10px] text-faint">{new Date(j.createdAt).toLocaleTimeString()}</span>
                  </div>
                  {j.stage && <div className="mt-1 text-[11px] text-muted">{j.stage}</div>}
                  {running && j.progress != null && (
                    <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-hover"><div className="h-full bg-accent transition-[width]" style={{ width: `${Math.round(j.progress * 100)}%` }} /></div>
                  )}
                  {j.error && <div className="mt-1.5 line-clamp-4 text-[11px] text-remove">{j.error}</div>}
                  {j.outputPath && j.status === "succeeded" && <div className="mt-1 truncate text-[11px] text-faint" title={j.outputPath}>{j.outputPath}</div>}
                  <div className="mt-2 flex gap-1.5">
                    {running && <Button size="sm" variant="danger" onClick={() => void api.cancelJob(j.id)}>Cancel</Button>}
                    {j.status === "succeeded" && j.outputPath && <Button size="sm" variant="ghost" onClick={() => void revealItemInDir(j.outputPath!)}><FolderOpen /> Show in Finder</Button>}
                  </div>
                </div>
              );
            })}
          </div>
        </D.Content>
      </D.Portal>
    </D.Root>
  );
}
