import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { AlertTriangle, ArrowDown, ArrowUp, CheckCircle2, Eye, FileVideo, Loader2, Plus, XCircle } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Badge, SectionTitle } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { FilmTile } from "@/components/FilmTile";
import { api } from "@/ipc/api";
import type { Asset } from "@/ipc/types";
import { cn, duration, errorMessage } from "@/lib/utils";
import { useEditor } from "@/stores/editor";

export async function pickAndImport() {
  const sel = await open({ multiple: true, title: "Import recorded parts", filters: [{ name: "Video", extensions: ["mp4", "mov", "mkv", "m4v"] }] });
  const paths = Array.isArray(sel) ? sel : sel ? [sel] : [];
  if (paths.length) await useEditor.getState().importPaths(paths);
}

function OrderBanner() {
  const order = useEditor((s) => s.order);
  const assets = useEditor((s) => s.assets);
  const project = useEditor((s) => s.project);
  const applyBundle = useEditor((s) => s.applyBundle);
  const [ids, setIds] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  useEffect(() => setIds([...assets].sort((a, b) => a.partOrder - b.partOrder).map((a) => a.id)), [assets]);
  if (!order || order.confirmed || assets.length === 0) return null;
  const move = (i: number, d: number) => {
    const n = [...ids];
    const j = i + d;
    if (j < 0 || j >= n.length) return;
    [n[i], n[j]] = [n[j], n[i]];
    setIds(n);
  };
  const confirm = async () => {
    if (!project) return;
    setBusy(true);
    try {
      applyBundle(await api.confirmPartOrder(project.id, ids));
      toast.success("Part order confirmed.");
    } catch (e) {
      toast.error(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className={cn("m-3 rounded-lg border p-3", order.ambiguous ? "border-review/50 bg-review/10" : "border-accent/40 bg-accent/10")}>
      <div className="mb-2 flex items-center gap-2 text-[13px] font-medium">
        {order.ambiguous ? <AlertTriangle className="size-4 text-review" /> : <CheckCircle2 className="size-4 text-accent" />}
        {order.ambiguous ? "Check the part order" : "Confirm the part order"}
      </div>
      {order.reasons.map((r) => <div key={r} className="mb-1 text-xs text-muted">{r}</div>)}
      <ol className="my-2 space-y-1">
        {ids.map((id, i) => {
          const a = assets.find((x) => x.id === id);
          return (
            <li key={id} className="flex items-center gap-1.5 rounded bg-bg/60 px-2 py-1 text-xs">
              <span className="w-4 text-faint tabular-nums">{i + 1}</span>
              <span className="min-w-0 flex-1 truncate">{a?.displayName}</span>
              <button className="rounded p-0.5 text-muted hover:bg-hover hover:text-fg disabled:opacity-30" disabled={i === 0} onClick={() => move(i, -1)} aria-label="Move up"><ArrowUp className="size-3" /></button>
              <button className="rounded p-0.5 text-muted hover:bg-hover hover:text-fg disabled:opacity-30" disabled={i === ids.length - 1} onClick={() => move(i, 1)} aria-label="Move down"><ArrowDown className="size-3" /></button>
            </li>
          );
        })}
      </ol>
      <Button size="sm" variant="primary" className="w-full" disabled={busy} onClick={confirm}>Confirm order</Button>
    </div>
  );
}

/** Short container label from the file extension (ffprobe's container name is a long alias list). */
function formatOf(a: Asset): string {
  const ext = a.path.split(".").pop()?.toLowerCase();
  return ext && ext.length <= 4 ? ext : a.info.container.split(",")[0];
}

function Status({ a }: { a: Asset }) {
  if (a.missing) return <Badge tone="remove"><XCircle className="size-3" />Missing</Badge>;
  if (a.analysisStatus === "pending" || a.analysisStatus === "running") return <Badge tone="accent"><Loader2 className="size-3 animate-spin" />Analyzing</Badge>;
  if (a.analysisStatus === "failed") return <Badge tone="remove">Analysis failed</Badge>;
  if (a.analysis && !a.analysis.levels?.reliable) return <Badge tone="review">Low contrast</Badge>;
  return <Badge tone="keep">Ready</Badge>;
}

export function MediaPanel() {
  const assets = useEditor((s) => s.assets);
  const parts = useEditor((s) => s.snapshot?.timeline.parts ?? []);
  const selection = useEditor((s) => s.selection);
  const setSelection = useEditor((s) => s.setSelection);
  const setSourceMode = useEditor((s) => s.setSourceMode);
  const sorted = [...assets].sort((a, b) => a.partOrder - b.partOrder);

  return (
    <div>
      <div className="p-3 pb-0">
        <SectionTitle action={<Button size="sm" variant="primary" onClick={() => void pickAndImport()}><Plus /> Import</Button>}>Recorded parts</SectionTitle>
      </div>
      <OrderBanner />
      {sorted.length === 0 ? (
        <button onClick={() => void pickAndImport()} className="m-3 flex w-[calc(100%-1.5rem)] flex-col items-center rounded-lg border border-dashed border-border-strong py-10 text-xs text-muted hover:border-accent hover:text-fg">
          <FileVideo className="mb-2 size-7 opacity-60" />
          Drop or import the parts
          <span className="mt-1 text-faint">MP4 · MOV · MKV from OBS</span>
        </button>
      ) : (
        <div className="space-y-2 p-3">
          {sorted.map((a, i) => {
            const part = parts.find((p) => p.assetId === a.id);
            const active = part && selection?.type === "part" && selection.id === part.id;
            const trimmed = part ? a.durationUs - (part.sourceOutUs - part.sourceInUs) : 0;
            return (
              <div key={a.id} onClick={() => part && setSelection({ type: "part", id: part.id })}
                className={cn("group cursor-default overflow-hidden rounded-lg border bg-raised/60 transition-colors hover:border-border-strong", active ? "border-accent" : "border-border")}>
                <div className="flex gap-2.5 p-2">
                  <div className="relative h-[54px] w-[96px] shrink-0 overflow-hidden rounded bg-bg">
                    {a.filmstrip ? <FilmTile fs={a.filmstrip} index={Math.min(2, a.filmstrip.count - 1)} height={54} /> : <div className="grid size-full place-items-center"><FileVideo className="size-5 text-faint" /></div>}
                    <span className="absolute left-1 top-1 rounded bg-black/70 px-1 text-[10px] font-semibold text-white">{i + 1}</span>
                    <span className="absolute bottom-1 right-1 rounded bg-black/70 px-1 text-[9px] font-medium uppercase text-white/80">{formatOf(a)}</span>
                  </div>
                  <div className="min-w-0 flex-1">
                    <div className="line-clamp-2 break-words text-[12px] font-medium leading-snug" title={a.path}>{a.displayName}</div>
                    <div className="mt-0.5 flex items-center gap-1 text-[11px] text-muted tabular-nums">
                      <span>{duration(a.durationUs)}</span>
                      <span className="text-faint">·</span>
                      <span>{a.info.height}p{Math.round(a.info.fpsNum / Math.max(1, a.info.fpsDen))}</span>
                    </div>
                    <div className="mt-1 flex flex-wrap items-center gap-1.5">
                      <Status a={a} />
                      {trimmed > 50_000 && <span className="whitespace-nowrap text-[10px] text-faint tabular-nums">−{(trimmed / 1e6).toFixed(1)}s trimmed</span>}
                      {!part && <Badge>not on timeline</Badge>}
                    </div>
                  </div>
                  <Tip content="Preview the original (untrimmed)">
                    <button onClick={(e) => { e.stopPropagation(); setSourceMode(a.id); }} className="self-start rounded p-1 text-muted opacity-0 hover:bg-hover hover:text-fg group-hover:opacity-100" aria-label="Preview source"><Eye className="size-3.5" /></button>
                  </Tip>
                </div>
                {a.info.variableFrameRate && <div className="border-t border-border px-2 py-1 text-[10px] text-review">Variable frame rate — export will conform to a constant rate</div>}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
