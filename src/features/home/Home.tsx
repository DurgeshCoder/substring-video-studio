import { useCallback, useEffect, useState } from "react";
import logoMark from "@/assets/logo-mark.svg";
import { Film, FolderOpen, MoreHorizontal, Pencil, Plus, Settings, Trash2, Wrench } from "lucide-react";
import * as DM from "@radix-ui/react-dropdown-menu";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Input } from "@/components/ui/controls";
import { api, fileSrc } from "@/ipc/api";
import type { ProjectSummary } from "@/ipc/types";
import { duration, errorMessage } from "@/lib/utils";
import { useApp } from "@/stores/app";
import { ThemeToggle } from "@/components/ThemeToggle";

export function Home() {
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const [creating, setCreating] = useState(false);
  const [renaming, setRenaming] = useState<ProjectSummary | null>(null);
  const [deleting, setDeleting] = useState<ProjectSummary | null>(null);
  const [name, setName] = useState("");
  const tools = useApp((s) => s.tools);
  const go = useApp((s) => s.go);
  const openProject = useApp((s) => s.openProject);

  const newRequested = useApp((s) => s.newProjectRequested);
  useEffect(() => {
    if (newRequested) { setCreating(true); useApp.getState().clearNewProject(); }
  }, [newRequested]);

  const load = useCallback(() => void api.listProjects().then(setProjects).catch((e) => toast.error(errorMessage(e))), []);
  useEffect(load, [load]);

  const create = async () => {
    try {
      const p = await api.createProject(name.trim() || "Untitled lecture");
      setCreating(false);
      setName("");
      openProject(p.id);
    } catch (e) {
      toast.error(errorMessage(e));
    }
  };

  return (
    <div className="flex h-full flex-col">
      <header data-tauri-drag-region className="flex h-12 shrink-0 items-center justify-between border-b border-border bg-panel pl-[var(--titlebar-inset)] pr-3">
        <div data-tauri-drag-region className="flex items-center gap-2 text-[13px] font-semibold">
          <img src={logoMark} alt="" className="size-6" draggable={false} /> AI Video Studio
        </div>
        <div className="flex items-center gap-1">
          <ThemeToggle />
          <Button variant="ghost" size="sm" onClick={() => go("settings")}><Settings /> Settings</Button>
        </div>
      </header>

      <main className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-6xl px-8 py-10">
          <div className="mb-8 flex items-end justify-between">
            <div>
              <h1 className="text-2xl font-semibold tracking-tight">Your lectures</h1>
              <p className="mt-1 text-sm text-muted">Import the recorded parts. AI Video Studio trims the silent start and end of each part, joins them in order with light fades, and exports.</p>
            </div>
            <Button variant="primary" size="lg" onClick={() => setCreating(true)} disabled={tools !== null && !tools.ok}><Plus /> New lecture</Button>
          </div>

          {tools && !tools.ok && (
            <div className="mb-6 flex items-start gap-3 rounded-lg border border-review/40 bg-review/10 p-4 text-sm">
              <Wrench className="mt-0.5 size-4 text-review" />
              <div className="flex-1">
                <div className="font-medium text-review">FFmpeg is required</div>
                <div className="mt-0.5 text-muted">{tools.message}</div>
              </div>
              <Button size="sm" onClick={() => go("settings")}>Open settings</Button>
            </div>
          )}

          {projects.length === 0 ? (
            <button onClick={() => setCreating(true)} className="flex w-full flex-col items-center justify-center rounded-xl border border-dashed border-border-strong py-20 text-muted transition-colors hover:border-accent hover:text-fg">
              <Film className="mb-3 size-10 opacity-60" />
              <div className="text-sm font-medium">Create your first lecture</div>
              <div className="mt-1 text-xs">Then drop parts like “12.1 …mp4”, “12.2 …mp4”, “12.3 …mp4”</div>
            </button>
          ) : (
            <div className="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-5">
              {projects.map((p) => (
                <div key={p.id} className="group overflow-hidden rounded-xl border border-border bg-panel transition-colors hover:border-border-strong">
                  <button className="block w-full text-left" onClick={() => openProject(p.id)}>
                    <div className="relative aspect-video bg-raised">
                      {p.thumbPath ? (
                        <img src={fileSrc(p.thumbPath)} className="absolute inset-0 size-full object-cover object-left-top" alt="" draggable={false} />
                      ) : (
                        <div className="grid size-full place-items-center"><Film className="size-8 text-faint" /></div>
                      )}
                      <span className="absolute bottom-2 right-2 rounded bg-black/70 px-1.5 py-0.5 text-[11px] tabular-nums text-white">{duration(p.sourceDurationUs)}</span>
                    </div>
                  </button>
                  <div className="flex items-center justify-between gap-2 px-3 py-2.5">
                    <button className="min-w-0 flex-1 text-left" onClick={() => openProject(p.id)}>
                      <div className="truncate text-[13px] font-medium">{p.name}</div>
                      <div className="text-[11px] text-muted">{p.partCount} part{p.partCount === 1 ? "" : "s"} · {new Date(p.updatedAt).toLocaleString()}</div>
                    </button>
                    <DM.Root>
                      <DM.Trigger className="rounded-md p-1 text-muted opacity-0 hover:bg-hover hover:text-fg group-hover:opacity-100 data-[state=open]:opacity-100" aria-label="Project actions"><MoreHorizontal className="size-4" /></DM.Trigger>
                      <DM.Portal>
                        <DM.Content align="end" className="z-50 min-w-40 rounded-md border border-border-strong bg-raised p-1 text-[13px] shadow-xl">
                          <DM.Item onSelect={() => openProject(p.id)} className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 outline-none data-[highlighted]:bg-hover"><FolderOpen className="size-3.5" /> Open</DM.Item>
                          <DM.Item onSelect={() => { setName(p.name); setRenaming(p); }} className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 outline-none data-[highlighted]:bg-hover"><Pencil className="size-3.5" /> Rename</DM.Item>
                          <DM.Item onSelect={() => setDeleting(p)} className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-remove outline-none data-[highlighted]:bg-remove/15"><Trash2 className="size-3.5" /> Delete project</DM.Item>
                        </DM.Content>
                      </DM.Portal>
                    </DM.Root>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </main>

      <Dialog open={creating} onOpenChange={setCreating} title="New lecture" description="A project keeps the parts, trims, joins and overlays. Your recordings are never modified."
        footer={<><Button variant="ghost" onClick={() => setCreating(false)}>Cancel</Button><Button variant="primary" onClick={create}>Create</Button></>}>
        <Input autoFocus placeholder="e.g. Lecture 12 — Bean Scopes" value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && void create()} />
      </Dialog>

      <Dialog open={!!renaming} onOpenChange={(o) => !o && setRenaming(null)} title="Rename lecture"
        footer={<><Button variant="ghost" onClick={() => setRenaming(null)}>Cancel</Button><Button variant="primary" onClick={async () => {
          if (!renaming) return;
          try { await api.renameProject(renaming.id, name.trim() || renaming.name); setRenaming(null); load(); } catch (e) { toast.error(errorMessage(e)); }
        }}>Save</Button></>}>
        <Input autoFocus value={name} onChange={(e) => setName(e.target.value)} />
      </Dialog>

      <Dialog open={!!deleting} onOpenChange={(o) => !o && setDeleting(null)} title="Delete project?"
        description="Removes the project, its edit history and cached previews. Your original recordings and exported videos are not touched."
        footer={<><Button variant="ghost" onClick={() => setDeleting(null)}>Cancel</Button><Button variant="danger" onClick={async () => {
          if (!deleting) return;
          try { await api.deleteProject(deleting.id); setDeleting(null); load(); } catch (e) { toast.error(errorMessage(e)); }
        }}>Delete project</Button></>}>
        <div className="text-sm">“{deleting?.name}”</div>
      </Dialog>
    </div>
  );
}
