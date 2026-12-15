import { useEffect, useMemo, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { AlertTriangle, CheckCircle2, FolderOpen, HardDrive, Loader2, Save, XCircle } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Field, Input, NumberInput, Row, Segmented, Select, Switch, type Option } from "@/components/ui/controls";
import { api } from "@/ipc/api";
import type { ExportEstimate, ExportPreset, ExportSettings } from "@/ipc/types";
import { bytes, duration, errorMessage } from "@/lib/utils";
import { useApp } from "@/stores/app";
import { useEditor } from "@/stores/editor";
import { useTranscripts } from "@/stores/transcript";

const DEFAULTS: Omit<ExportSettings, "destPath"> = {
  resolution: "original", width: null, height: null, fps: "source", codec: "h264", quality: "high", bitrateKbps: null,
  encoder: "hardware", audioBitrateKbps: 192, range: "all", inUs: null, outUs: null, overwrite: false, writeReport: true, loudness: "off", embedChapters: true, embedCaptions: false, audioCleanup: "off",
};

const CLEANUP: Option<ExportSettings["audioCleanup"]>[] = [
  { value: "off", label: "Off — as recorded" },
  { value: "light", label: "Light — remove rumble and steady noise" },
  { value: "voice", label: "Voice — light + gentle compression" },
];

const LOUDNESS: Option<ExportSettings["loudness"]>[] = [
  { value: "off", label: "Off — keep recorded levels" },
  { value: "course", label: "Course — −16 LUFS, −1.5 dBTP" },
  { value: "youtube", label: "YouTube — −14 LUFS, −1 dBTP" },
  { value: "podcast", label: "Podcast — −16 LUFS, narrower range" },
];

const RES: Option<ExportSettings["resolution"]>[] = [
  { value: "original", label: "Original (source size)" }, { value: "1080p", label: "1080p — 1920×1080" }, { value: "720p", label: "720p — 1280×720" }, { value: "custom", label: "Custom…" },
];
const QUALITY: Option<ExportSettings["quality"]>[] = [
  { value: "high", label: "High" }, { value: "balanced", label: "Balanced" }, { value: "small", label: "Small" }, { value: "custom", label: "Bitrate" },
];

function slug(name: string) {
  return name.replace(/[\\/:*?"<>|]+/g, " ").replace(/\s+/g, " ").trim() || "lecture";
}

export function ExportDialog({ open, onOpenChange }: { open: boolean; onOpenChange: (o: boolean) => void }) {
  const project = useEditor((s) => s.project);
  const hasTranscript = useTranscripts((s) => Object.keys(s.transcripts).length > 0 && s.projectId === project?.id);
  useEffect(() => {
    if (open && project) void useTranscripts.getState().load(project.id);
  }, [open, project]);
  const inUs = useEditor((s) => s.inUs);
  const outUs = useEditor((s) => s.outUs);
  const pending = useEditor((s) => s.suggestions.filter((x) => x.status === "pending").length);
  const tools = useApp((s) => s.tools);
  const settings = useApp((s) => s.settings);
  const jobs = useApp((s) => s.jobs);
  const [es, setEs] = useState<ExportSettings>({ ...DEFAULTS, destPath: "" });
  const [presets, setPresets] = useState<ExportPreset[]>([]);
  const [presetId, setPresetId] = useState<string>("custom");
  const [estimate, setEstimate] = useState<ExportEstimate | null>(null);
  const [estErr, setEstErr] = useState<string | null>(null);
  const [jobId, setJobId] = useState<string | null>(null);
  const [presetName, setPresetName] = useState("");
  const job = jobId ? jobs[jobId] : undefined;
  const active = job && (job.status === "queued" || job.status === "running" || job.status === "validating");

  useEffect(() => {
    if (!open) return;
    setJobId(null);
    void api.listExportPresets().then((p) => {
      setPresets(p);
      const def = p.find((x) => x.id === settings?.export.defaultPresetId) ?? p.find((x) => x.id === "builtin-youtube-1080");
      setEs((cur) => ({ ...cur, ...(def?.config ?? {}), inUs, outUs, range: inUs !== null && outUs !== null && outUs > inUs ? cur.range : "all" }));
      setPresetId(def?.id ?? "custom");
    });
    if (project && !es.destPath && settings?.export.defaultDir) {
      setEs((cur) => ({ ...cur, destPath: `${settings.export.defaultDir}/${slug(project.name)}.mp4` }));
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  // Debounced estimate.
  useEffect(() => {
    if (!open || !project || active) return;
    const t = setTimeout(() => {
      api.estimateExport(project.id, { ...es, destPath: es.destPath || "/tmp/estimate.mp4" })
        .then((e) => { setEstimate(e); setEstErr(null); })
        .catch((e) => setEstErr(errorMessage(e)));
    }, 250);
    return () => clearTimeout(t);
  }, [es, open, project, active]);

  const set = (patch: Partial<ExportSettings>) => { setEs((c) => ({ ...c, ...patch })); setPresetId("custom"); };
  const presetOptions = useMemo<Option<string>[]>(() => [...presets.map((p) => ({ value: p.id, label: p.builtin ? p.name : `★ ${p.name}` })), { value: "custom", label: "Custom" }], [presets]);

  const choose = async () => {
    const p = await save({ title: "Export lecture", defaultPath: es.destPath || `${slug(project?.name ?? "lecture")}.mp4`, filters: [{ name: "MP4 video", extensions: ["mp4"] }, { name: "QuickTime", extensions: ["mov"] }] });
    if (p) setEs((c) => ({ ...c, destPath: p, overwrite: false }));
  };

  const start = async () => {
    if (!project) return;
    try {
      const id = await api.startExport(project.id, { ...es, embedCaptions: es.embedCaptions && hasTranscript });
      setJobId(id);
    } catch (e) {
      toast.error(errorMessage(e));
    }
  };

  const hevcOk = es.encoder === "hardware" ? tools?.hasHevcVideotoolbox : false;
  const hwOk = es.codec === "hevc" ? tools?.hasHevcVideotoolbox : tools?.hasVideotoolbox;
  const ioValid = inUs !== null && outUs !== null && outUs > inUs;
  const lowSpace = estimate?.freeBytes != null && estimate.freeBytes < estimate.estimatedBytes * 1.2;

  const footer = job ? (
    active ? <Button variant="danger" onClick={() => void api.cancelJob(job.id)}><XCircle /> Cancel export</Button> : (
      <>
        {job.status === "succeeded" && job.outputPath && <Button onClick={() => void revealItemInDir(job.outputPath!)}><FolderOpen /> Show in Finder</Button>}
        <Button variant="ghost" onClick={() => setJobId(null)}>Back to settings</Button>
        <Button variant="primary" onClick={() => onOpenChange(false)}>Done</Button>
      </>
    )
  ) : (
    <>
      <Button variant="ghost" onClick={() => onOpenChange(false)}>Cancel</Button>
      <Button variant="primary" disabled={!es.destPath || !tools?.ok || (estimate?.destExists && !es.overwrite) || lowSpace} onClick={() => void start()}>Export</Button>
    </>
  );

  return (
    <Dialog open={open} onOpenChange={onOpenChange} title="Export lecture" description="Renders a new file. Your recordings are never modified." className="w-[600px]" footer={footer}>
      {job ? (
        <div className="py-4">
          <div className="mb-3 flex items-center gap-2 text-sm font-medium">
            {active && <Loader2 className="size-4 animate-spin text-accent" />}
            {job.status === "succeeded" && <CheckCircle2 className="size-4 text-keep" />}
            {(job.status === "failed" || job.status === "interrupted") && <XCircle className="size-4 text-remove" />}
            {job.status === "succeeded" ? "Export finished and validated" : job.status === "failed" ? "Export failed" : job.status === "cancelled" ? "Export cancelled — no output written" : job.stage ?? "Starting…"}
          </div>
          {active && (
            <div className="h-2 overflow-hidden rounded-full bg-hover">
              <div className="h-full rounded-full bg-accent transition-[width]" style={{ width: `${Math.round((job.progress ?? 0) * 100)}%` }} />
            </div>
          )}
          {active && <div className="mt-2 text-xs text-muted tabular-nums">{Math.round((job.progress ?? 0) * 100)}% · {job.stage}</div>}
          {job.error && <div className="mt-3 whitespace-pre-wrap rounded-md border border-remove/40 bg-remove/10 p-3 text-xs text-remove">{job.error}</div>}
          {job.status === "succeeded" && <div className="mt-2 break-all text-xs text-muted">{job.outputPath}</div>}
          {active && <p className="mt-4 text-[11px] text-faint">You can close this dialog — the export keeps running (see Jobs). The file is written under a hidden temporary name and only appears once it passes validation.</p>}
        </div>
      ) : (
        <div className="space-y-4">
          {pending > 0 && (
            <div className="flex items-start gap-2 rounded-md border border-review/40 bg-review/10 p-2.5 text-xs text-review">
              <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />{pending} trim suggestion{pending > 1 ? "s are" : " is"} still pending. Pending trims are not applied — those edges stay in the export.
            </div>
          )}
          <Field label="Preset"><Select value={presetId} options={presetOptions} onChange={(id) => {
            setPresetId(id);
            const p = presets.find((x) => x.id === id);
            if (p) setEs((c) => ({ ...c, ...DEFAULTS, ...p.config, destPath: c.destPath, inUs: c.inUs, outUs: c.outUs, range: c.range, overwrite: c.overwrite }));
          }} /></Field>

          <Field label="Save to">
            <div className="flex gap-2">
              <Input readOnly value={es.destPath} placeholder="Choose where to save…" className="flex-1 truncate" onClick={() => void choose()} />
              <Button onClick={() => void choose()}><FolderOpen /> Choose</Button>
            </div>
          </Field>
          {estimate?.destExists && (
            <Row label="A file with this name exists. Replace it?" hint="The old file is only replaced after the new one passes validation.">
              <Switch checked={es.overwrite} onChange={(v) => setEs((c) => ({ ...c, overwrite: v }))} />
            </Row>
          )}

          <div className="grid grid-cols-2 gap-3">
            <Field label="Resolution"><Select value={es.resolution} options={RES} onChange={(v) => set({ resolution: v, width: v === "custom" ? es.width ?? 1920 : null, height: v === "custom" ? es.height ?? 1080 : null })} /></Field>
            <Field label="Frame rate"><Select value={es.fps} options={[{ value: "source", label: "Same as source" }, { value: "30", label: "30 fps" }, { value: "60", label: "60 fps" }]} onChange={(v) => set({ fps: v })} /></Field>
          </div>
          {es.resolution === "custom" && (
            <div className="grid grid-cols-2 gap-3">
              <Field label="Width"><NumberInput value={es.width ?? 1920} min={320} max={7680} step={2} onChange={(v) => set({ width: v })} suffix="px" /></Field>
              <Field label="Height"><NumberInput value={es.height ?? 1080} min={240} max={4320} step={2} onChange={(v) => set({ height: v })} suffix="px" /></Field>
            </div>
          )}
          <div className="grid grid-cols-2 gap-3">
            <Field label="Codec"><Segmented value={es.codec} options={[{ value: "h264", label: "H.264" }, { value: "hevc", label: "HEVC", disabled: !tools?.hasHevcVideotoolbox && es.encoder === "hardware" }]} onChange={(v) => set({ codec: v, encoder: v === "hevc" && !hevcOk ? "hardware" : es.encoder })} /></Field>
            <Field label="Encoder" hint={!hwOk && es.encoder === "hardware" ? "Hardware encoder not available — choose Software" : es.encoder === "hardware" ? "Apple VideoToolbox — fast" : "x264 — slower, best quality per MB"}>
              <Segmented value={es.encoder} options={[{ value: "hardware", label: "Hardware" }, { value: "software", label: "Software", disabled: es.codec === "hevc" || !tools?.hasLibx264 }]} onChange={(v) => set({ encoder: v })} />
            </Field>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <Field label="Quality"><Segmented value={es.quality} options={QUALITY} onChange={(v) => set({ quality: v, bitrateKbps: v === "custom" ? es.bitrateKbps ?? 8000 : null })} /></Field>
            <Field label="Audio (AAC)"><Select value={String(es.audioBitrateKbps) as "192"} onChange={(v) => set({ audioBitrateKbps: Number(v) })}
              options={(["128", "160", "192", "256", "320"] as const).map((v) => ({ value: v as "192", label: `${v} kbps` }))} /></Field>
          </div>
          {es.quality === "custom" && <Field label="Video bitrate"><NumberInput value={es.bitrateKbps ?? 8000} min={500} max={100000} step={500} onChange={(v) => set({ bitrateKbps: v })} suffix="kbps" /></Field>}
          <Field label="Audio clean-up" hint={es.audioCleanup === "off" ? "Fan hum, AC noise and desk rumble stay as recorded" : "Applied on export only (preview plays the original). Never mutes quiet speech."}>
            <Select value={es.audioCleanup} options={CLEANUP} onChange={(v) => set({ audioCleanup: v })} />
          </Field>
          <Field label="Loudness" hint={es.loudness === "off" ? "Audio levels are exported as recorded" : "Measures the whole lecture first, then applies one gain where possible, so the voice stays natural. The result is measured again and written to the cut report."}>
            <Select value={es.loudness} options={LOUDNESS} onChange={(v) => set({ loudness: v })} />
          </Field>
          <Field label="Range">
            <Segmented value={es.range} options={[{ value: "all", label: "Whole lecture" }, { value: "inout", label: "In → Out marks", disabled: !ioValid }]} onChange={(v) => setEs((c) => ({ ...c, range: v, inUs, outUs }))} />
          </Field>
          <Row label="Embed chapters" hint={es.range === "all" ? "Part and recording chapters, timed on the edited lecture (see the Chapters tab)" : "Only for whole-lecture exports"}><Switch checked={es.embedChapters && es.range === "all"} disabled={es.range !== "all"} onChange={(v) => setEs((c) => ({ ...c, embedChapters: v }))} /></Row>
          <Row label="Embed captions" hint={!hasTranscript ? "Transcribe the lecture first (Text tab)" : es.range === "all" ? "Soft subtitle track from the transcript; viewers can switch it on. Upload the .srt to YouTube separately." : "Only for whole-lecture exports"}>
            <Switch checked={es.embedCaptions && es.range === "all" && hasTranscript} disabled={es.range !== "all" || !hasTranscript} onChange={(v) => setEs((c) => ({ ...c, embedCaptions: v }))} />
          </Row>
          <Row label="Write cut report (JSON)" hint="Lists every trim, join and overlay next to the video"><Switch checked={es.writeReport} onChange={(v) => setEs((c) => ({ ...c, writeReport: v }))} /></Row>

          <div className="flex items-center gap-4 rounded-md border border-border bg-bg/60 p-3 text-xs">
            <HardDrive className="size-4 text-muted" />
            {estimate ? (
              <div className="grid flex-1 grid-cols-3 gap-2">
                <div><div className="text-faint">Length</div><div className="tabular-nums">{duration(estimate.durationUs)}</div></div>
                <div><div className="text-faint">Output</div><div className="tabular-nums">{estimate.width}×{estimate.height}</div></div>
                <div><div className="text-faint">Est. size</div><div className={lowSpace ? "text-remove" : "tabular-nums"}>~{bytes(estimate.estimatedBytes)}{estimate.freeBytes != null && <span className="text-faint"> · {bytes(estimate.freeBytes)} free</span>}</div></div>
              </div>
            ) : <div className="text-faint">{estErr ?? "Estimating…"}</div>}
          </div>
          {estimate?.encoderNote && <div className="text-[11px] text-review">{estimate.encoderNote}</div>}

          <div className="flex items-center gap-2 border-t border-border pt-3">
            <Input placeholder="Save these settings as a preset…" value={presetName} onChange={(e) => setPresetName(e.target.value)} className="flex-1" />
            <Button size="sm" disabled={!presetName.trim()} onClick={async () => {
              const { destPath: _d, inUs: _i, outUs: _o, overwrite: _w, ...config } = es;
              void _d; void _i; void _o; void _w;
              try { setPresets(await api.saveExportPreset(presetName.trim(), config)); setPresetName(""); toast.success("Preset saved"); } catch (e) { toast.error(errorMessage(e)); }
            }}><Save /> Save preset</Button>
          </div>
        </div>
      )}
    </Dialog>
  );
}
