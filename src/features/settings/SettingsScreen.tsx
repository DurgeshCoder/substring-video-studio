import { useEffect, useState, type ReactNode } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Monitor, Moon, Palette, Sun } from "lucide-react";
import { ArrowLeft, AudioLines, Bot, CheckCircle2, Cpu, Film, FolderOpen, HardDrive, Lock, RefreshCw, Scissors, Share, Timer, Keyboard, SlidersHorizontal, XCircle } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Field, Input, NumberInput, Row, Segmented, Select, Slider, Switch } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { api } from "@/ipc/api";
import type { ExportPreset, GapAction, Settings } from "@/ipc/types";
import { FONT_STACKS } from "@/lib/raster";
import { bytes, cn, errorMessage } from "@/lib/utils";
import { useApp } from "@/stores/app";
import { JOIN_OPTIONS } from "@/features/transitions/TransitionsPanel";
import { ShortcutList } from "@/features/help/ShortcutsDialog";
import { isMac, kbd } from "@/lib/shortcuts";
import { UI_ZOOM_MAX, UI_ZOOM_MIN, UI_ZOOM_STEP, asTheme, type ThemePref } from "@/lib/appearance";
import { AiSettings, TranscriptionSettings } from "./SpeechAiSettings";

type Section = "appearance" | "editing" | "trim" | "pauses" | "transcription" | "ai" | "export" | "shortcuts" | "tools" | "storage" | "later";
const SECTIONS: { id: Section; label: string; icon: ReactNode }[] = [
  { id: "appearance", label: "Appearance", icon: <Palette /> },
  { id: "editing", label: "Editing defaults", icon: <Film /> },
  { id: "trim", label: "Edge trim detection", icon: <Scissors /> },
  { id: "pauses", label: "Silent pauses", icon: <Timer /> },
  { id: "transcription", label: "Transcription", icon: <AudioLines /> },
  { id: "ai", label: "AI assistant", icon: <Bot /> },
  { id: "export", label: "Export", icon: <Share /> },
  { id: "shortcuts", label: "Keyboard shortcuts", icon: <Keyboard /> },
  { id: "tools", label: "FFmpeg", icon: <Cpu /> },
  { id: "storage", label: "Storage", icon: <HardDrive /> },
  { id: "later", label: "Later builds", icon: <Lock /> },
];

function Card({ title, children, hint }: { title: string; children: ReactNode; hint?: string }) {
  return (
    <section className="rounded-xl border border-border bg-panel p-5">
      <h2 className="text-sm font-semibold">{title}</h2>
      {hint && <p className="mt-1 text-xs text-muted">{hint}</p>}
      <div className="mt-4 space-y-4">{children}</div>
    </section>
  );
}

export function SettingsScreen() {
  const saved = useApp((s) => s.settings);
  const tools = useApp((s) => s.tools);
  const back = useApp((s) => s.back);
  const [s, setS] = useState<Settings | null>(saved);
  const [section, setSection] = useState<Section>("appearance");
  const [paths, setPaths] = useState<{ dataDir: string; cacheDir: string } | null>(null);
  const [presets, setPresets] = useState<ExportPreset[]>([]);
  // Appearance applies (and saves) at once; keep other unsaved edits when it changes.
  useEffect(() => setS((prev) => (prev && saved ? { ...prev, general: saved.general } : saved)), [saved]);
  useEffect(() => {
    void api.appPaths().then(setPaths);
    void api.listExportPresets().then(setPresets);
  }, []);
  if (!s) return null;
  const dirty = JSON.stringify(s) !== JSON.stringify(saved);
  const patch = <K extends keyof Settings>(k: K, v: Partial<Settings[K]>) => setS({ ...s, [k]: { ...s[k], ...v } });

  const saveAll = async () => {
    try {
      await useApp.getState().saveSettings(s);
      await useApp.getState().refreshTools();
      toast.success("Settings saved");
    } catch (e) {
      toast.error(errorMessage(e));
    }
  };

  return (
    <div className="flex h-full flex-col">
      <header data-tauri-drag-region className="flex h-12 shrink-0 items-center gap-2 border-b border-border bg-panel pl-[var(--titlebar-inset)] pr-3">
        <Button variant="ghost" size="sm" onClick={back}><ArrowLeft /> Back</Button>
        <div data-tauri-drag-region className="flex items-center gap-2 text-[13px] font-semibold"><SlidersHorizontal className="size-4 text-accent" /> Settings</div>
        <div data-tauri-drag-region className="flex-1" />
        {dirty && <span className="text-[11px] text-review">Unsaved changes</span>}
        <Button variant="ghost" size="sm" disabled={!dirty} onClick={() => setS(saved)}>Revert</Button>
        <Button variant="primary" size="sm" disabled={!dirty} onClick={() => void saveAll()}>Save</Button>
      </header>
      <div className="flex min-h-0 flex-1">
        <nav className="w-60 shrink-0 space-y-0.5 border-r border-border bg-panel p-3">
          {SECTIONS.map((x) => (
            <button key={x.id} onClick={() => setSection(x.id)}
              className={cn("flex w-full items-center gap-2.5 rounded-md px-3 py-2 text-left text-[13px] text-muted hover:bg-hover hover:text-fg [&_svg]:size-4", section === x.id && "bg-raised text-fg")}>
              {x.icon}{x.label}
            </button>
          ))}
        </nav>
        <main className="min-h-0 flex-1 overflow-y-auto">
          <div className="mx-auto max-w-2xl space-y-5 p-8">
            {section === "appearance" && <AppearanceCard />}
            {section === "editing" && (
              <Card title="Editing defaults" hint="Used for new lectures. Existing lectures keep their own values.">
                <div className="grid grid-cols-2 gap-4">
                  <Field label="Lecture fade in"><NumberInput value={s.editing.fadeInMs} min={0} max={5000} step={100} suffix="ms" onChange={(v) => patch("editing", { fadeInMs: v })} /></Field>
                  <Field label="Lecture fade out"><NumberInput value={s.editing.fadeOutMs} min={0} max={5000} step={100} suffix="ms" onChange={(v) => patch("editing", { fadeOutMs: v })} /></Field>
                </div>
                <Field label="Join style"><Segmented value={s.editing.joinKind} options={JOIN_OPTIONS} onChange={(v) => patch("editing", { joinKind: v })} /></Field>
                <Field label="Join duration" hint="Light and quick (300–600 ms) suits lectures."><NumberInput value={s.editing.joinMs} min={100} max={2000} step={50} suffix="ms" onChange={(v) => patch("editing", { joinMs: v })} /></Field>
                <Field label="Natural pause between parts" hint="Target gap between the last word of a part and the first word of the next (0 = keep the silence as trimmed).">
                  <NumberInput value={s.editing.joinPauseMs} min={0} max={2000} step={50} suffix="ms" onChange={(v) => patch("editing", { joinPauseMs: v === 0 ? 0 : Math.max(300, v) })} />
                </Field>
                <Row label="Snapping on the timeline"><Switch checked={s.editing.snapping} onChange={(v) => patch("editing", { snapping: v })} /></Row>
                <Field label="Default overlay font"><Select value={s.editing.defaultFont || FONT_STACKS[0].value} options={FONT_STACKS} onChange={(v) => patch("editing", { defaultFont: v })} /></Field>
              </Card>
            )}
            {section === "trim" && (
              <Card title="Edge trim detection" hint="Only the silent start and end of each part are suggested. Thresholds are measured per recording from its own noise floor; these values only shape the padding and sensitivity. Re-analyze a part to apply changes.">
                <div className="grid grid-cols-2 gap-4">
                  <Field label="Keep before first word" hint="Lead-in padding"><NumberInput value={s.trim.leadInMs} min={100} max={3000} step={50} suffix="ms" onChange={(v) => patch("trim", { leadInMs: v })} /></Field>
                  <Field label="Keep after last word" hint="Tail padding"><NumberInput value={s.trim.tailMs} min={200} max={5000} step={50} suffix="ms" onChange={(v) => patch("trim", { tailMs: v })} /></Field>
                  <Field label="Minimum speech run" hint="Shorter sounds (clicks) are not treated as speech"><NumberInput value={s.trim.minSpeechMs} min={100} max={2000} step={50} suffix="ms" onChange={(v) => patch("trim", { minSpeechMs: v })} /></Field>
                  <Field label="Sensitivity above noise floor" hint="Lower = more sensitive = trims less"><NumberInput value={s.trim.thresholdOffsetDb} min={3} max={20} step={0.5} suffix="dB" onChange={(v) => patch("trim", { thresholdOffsetDb: v })} /></Field>
                </div>
                <Field label="Teaching audio track" hint="For OBS recordings with several audio tracks (1 = first)">
                  <NumberInput value={s.trim.teachingAudioIndex + 1} min={1} max={8} onChange={(v) => patch("trim", { teachingAudioIndex: Math.max(0, v - 1) })} />
                </Field>
                <div>
                  <div className="mb-1.5 text-xs font-medium text-muted">Webcam areas ignored by the screen-activity check</div>
                  {s.trim.webcamMasks.map((m, i) => (
                    <div key={i} className="mb-1 flex items-center gap-2 text-[11px] text-muted">
                      <span className="w-16">Area {i + 1}</span>
                      {(["x", "y", "w", "h"] as const).map((k) => (
                        <NumberInput key={k} className="w-20" value={Math.round(m[k] * 100)} min={0} max={100} suffix={`${k}%`}
                          onChange={(v) => patch("trim", { webcamMasks: s.trim.webcamMasks.map((q, j) => (j === i ? { ...q, [k]: v / 100 } : q)) })} />
                      ))}
                      <Button size="icon-sm" variant="ghost" onClick={() => patch("trim", { webcamMasks: s.trim.webcamMasks.filter((_, j) => j !== i) })}><XCircle /></Button>
                    </div>
                  ))}
                  <Button size="sm" variant="ghost" onClick={() => patch("trim", { webcamMasks: [...s.trim.webcamMasks, { x: 0.78, y: 0.7, w: 0.22, h: 0.3 }] })}>Add area</Button>
                </div>
              </Card>
            )}
            {section === "pauses" && (
              <Card title="Silent pauses inside a part" hint="Finds stretches with no speech between words, for example typing without talking. They appear in Review → Silent pauses and nothing changes until you approve each one (or approve all). Re-analyze a part to apply detection changes.">
                <Row label="Find silent pauses"><Switch checked={s.gaps.detect} onChange={(v) => patch("gaps", { detect: v })} /></Row>
                <Field label="When I approve a pause" hint="A and B are applied only after your approval. Undo (⌘Z) reverts any of them.">
                  <Segmented<GapAction> value={s.gaps.action} onChange={(v) => patch("gaps", { action: v })} options={[
                    { value: "speed", label: "A · Speed up" },
                    { value: "cut", label: "B · Cut (review)" },
                    { value: "auto", label: "C · Auto cut 🔒", disabled: true, hint: "Locked: cutting without your review needs measured qualification on your own lectures (Qualified Auto, later build)." },
                  ]} />
                </Field>
                <div className="grid grid-cols-2 gap-4">
                  <Field label="Shortest pause to find" hint="Silence between words longer than this">
                    <Segmented value={String(s.gaps.minMs)} onChange={(v) => patch("gaps", { minMs: Number(v) })}
                      options={[1000, 2000, 3000, 5000].map((ms) => ({ value: String(ms), label: `${ms / 1000}s` }))} />
                  </Field>
                  <Field label="Keep around words" hint="Breathing room kept after the last word and before the next">
                    <NumberInput value={s.gaps.padMs} min={100} max={1000} step={50} suffix="ms" onChange={(v) => patch("gaps", { padMs: v })} />
                  </Field>
                  <Field label="Speed-up factor" hint="Used by option A">
                    <Segmented value={String(s.gaps.speed)} onChange={(v) => patch("gaps", { speed: Number(v) })}
                      options={[2, 4, 6, 8].map((x) => ({ value: String(x), label: `${x}×` }))} />
                  </Field>
                </div>
              </Card>
            )}
            {section === "transcription" && <TranscriptionSettings s={s} patch={patch} Card={Card} />}
            {section === "ai" && <AiSettings s={s} saved={saved} patch={patch} Card={Card} />}
            {section === "shortcuts" && (
              <Card title="Keyboard shortcuts" hint="Defaults follow Camtasia for Mac, so the keys you already know work here. Press ⌘/ anywhere to see this list. Rebinding comes in a later build.">
                <ShortcutList />
              </Card>
            )}
            {section === "export" && (
              <Card title="Export">
                <Field label="Default folder">
                  <div className="flex gap-2">
                    <Input readOnly value={s.export.defaultDir ?? ""} placeholder="Ask every time" className="flex-1" />
                    <Button onClick={async () => { const d = await open({ directory: true, title: "Default export folder" }); if (typeof d === "string") patch("export", { defaultDir: d }); }}><FolderOpen /> Choose</Button>
                    {s.export.defaultDir && <Button variant="ghost" onClick={() => patch("export", { defaultDir: null })}>Clear</Button>}
                  </div>
                </Field>
                <Field label="Default preset">
                  <Select value={s.export.defaultPresetId ?? "builtin-youtube-1080"} options={presets.map((p) => ({ value: p.id, label: p.name }))} onChange={(v) => patch("export", { defaultPresetId: v })} />
                </Field>
                <Row label="Decode the whole file after export" hint="Slower, but catches corrupt output before it is published"><Switch checked={s.export.validateFullDecode} onChange={(v) => patch("export", { validateFullDecode: v })} /></Row>
                {presets.filter((p) => !p.builtin).length > 0 && (
                  <div>
                    <div className="mb-1.5 text-xs font-medium text-muted">Your presets</div>
                    {presets.filter((p) => !p.builtin).map((p) => (
                      <div key={p.id} className="flex items-center justify-between rounded-md px-2 py-1 text-xs hover:bg-hover">
                        {p.name}
                        <Button size="sm" variant="ghost" onClick={async () => setPresets(await api.deleteExportPreset(p.id))}>Delete</Button>
                      </div>
                    ))}
                  </div>
                )}
              </Card>
            )}
            {section === "tools" && (
              <Card title="FFmpeg" hint={`Substring Video Studio uses your installed FFmpeg. Leave the paths empty to detect automatically (${isMac ? "Homebrew, /usr/local, PATH" : "PATH, winget, Scoop, Chocolatey, C:\\ffmpeg"}).`}>
                <div className={cn("flex items-start gap-2 rounded-md border p-3 text-xs", tools?.ok ? "border-keep/40 bg-keep/10" : "border-remove/40 bg-remove/10")}>
                  {tools?.ok ? <CheckCircle2 className="size-4 text-keep" /> : <XCircle className="size-4 text-remove" />}
                  <div className="flex-1 space-y-0.5">
                    <div className="font-medium">{tools?.message}</div>
                    {tools?.ffmpegPath && <div className="text-muted">ffmpeg: {tools.ffmpegPath} {tools.ffmpegVersion && `(${tools.ffmpegVersion})`}</div>}
                    {tools?.ffprobePath && <div className="text-muted">ffprobe: {tools.ffprobePath}</div>}
                    {tools && <div className="text-muted">H.264 hardware: {tools.hasVideotoolbox ? "yes" : "no"} · HEVC hardware: {tools.hasHevcVideotoolbox ? "yes" : "no"} · x264: {tools.hasLibx264 ? "yes" : "no"}</div>}
                  </div>
                  <Button size="sm" variant="ghost" onClick={() => void useApp.getState().refreshTools()}><RefreshCw /> Re-check</Button>
                </div>
                <Field label="ffmpeg path (optional)"><Input value={s.tools.ffmpegPath ?? ""} placeholder={isMac ? "/opt/homebrew/bin/ffmpeg" : "C:\\ffmpeg\\bin\\ffmpeg.exe"} onChange={(e) => patch("tools", { ffmpegPath: e.target.value || null })} /></Field>
                <Field label="ffprobe path (optional)"><Input value={s.tools.ffprobePath ?? ""} placeholder={isMac ? "/opt/homebrew/bin/ffprobe" : "C:\\ffmpeg\\bin\\ffprobe.exe"} onChange={(e) => patch("tools", { ffprobePath: e.target.value || null })} /></Field>
                <p className="text-[11px] text-faint">Install with {isMac ? "Homebrew" : "winget"}: <code className="rounded bg-raised px-1">{isMac ? "brew install ffmpeg" : "winget install Gyan.FFmpeg"}</code></p>
              </Card>
            )}
            {section === "storage" && (
              <Card title="Storage" hint="Projects and caches live in the app folders below. Original recordings are only referenced, never copied or modified.">
                <Field label="Projects database"><Input readOnly value={paths?.dataDir ?? ""} /></Field>
                <Field label="Cache (thumbnails, waveforms, preview copies, render temp)"><Input readOnly value={paths?.cacheDir ?? ""} /></Field>
                <Row label="Clear preview copies and render temp files" hint="MKV preview copies are rebuilt when a project is opened">
                  <Button size="sm" variant="secondary" onClick={async () => {
                    try { const n = await api.clearCache(); toast.success(`Freed ${bytes(n)}`); } catch (e) { toast.error(errorMessage(e)); }
                  }}>Clear cache</Button>
                </Row>
              </Card>
            )}
            {section === "later" && (
              <Card title="Coming in later builds" hint="Shown so you know what is planned. None of these run in Build 1.">
                {["Qualified Auto mode (hands-off trims after measured qualification)", "Auto cut of silent pauses without review (needs qualification)", "Auto-apply speech edits without review (needs qualification)", "Burned-in captions (this FFmpeg build has no subtitle renderer)", "Intro / outro templates"].map((n) => (
                  <Tip key={n} content="Available in a later build">
                    <div className="flex cursor-not-allowed items-center justify-between rounded-md border border-border px-3 py-2 text-xs text-faint opacity-70">
                      <span>{n}</span><Switch checked={false} onChange={() => {}} disabled />
                    </div>
                  </Tip>
                ))}
              </Card>
            )}
          </div>
        </main>
      </div>
    </div>
  );
}

function AppearanceCard() {
  const settings = useApp((st) => st.settings);
  const setTheme = useApp((st) => st.setTheme);
  const setUiZoom = useApp((st) => st.setUiZoom);
  const zoom = settings?.general.uiScale || 1;
  const [drag, setDrag] = useState<number | null>(null);
  if (!settings) return null;
  const theme = asTheme(settings.general.theme);
  const THEMES: { id: ThemePref; label: string; icon: ReactNode }[] = [
    { id: "dark", label: "Dark", icon: <Moon /> },
    { id: "light", label: "Light", icon: <Sun /> },
    { id: "system", label: "Same as system", icon: <Monitor /> },
  ];
  return (
    <Card title="Appearance" hint="Applied at once and remembered.">
      <Field label="Theme">
        <div className="grid grid-cols-3 gap-2">
          {THEMES.map((t) => (
            <button key={t.id} onClick={() => setTheme(t.id)}
              className={cn("flex flex-col items-center gap-2 rounded-lg border p-3 text-[12px] transition-colors [&_svg]:size-5",
                theme === t.id ? "border-accent bg-accent/10 text-fg" : "border-border text-muted hover:border-border-strong hover:text-fg")}>
              {t.icon}{t.label}
            </button>
          ))}
        </div>
      </Field>
      <Field label={`Interface size · ${drag ?? Math.round(zoom * 100)}%`} hint={`Bigger or smaller text and buttons. Shortcuts: ${kbd("uiZoomIn")} bigger, ${kbd("uiZoomOut")} smaller, ${kbd("uiZoomReset")} actual size.`}>
        <div className="flex items-center gap-3">
          <Button size="sm" variant="secondary" onClick={() => setUiZoom(zoom - UI_ZOOM_STEP)} disabled={zoom <= UI_ZOOM_MIN}>A−</Button>
          <Slider value={drag ?? Math.round(zoom * 100)} min={UI_ZOOM_MIN * 100} max={UI_ZOOM_MAX * 100} step={10} onChange={setDrag} onCommit={(v) => { setDrag(null); setUiZoom(v / 100); }} />
          <Button size="sm" variant="secondary" onClick={() => setUiZoom(zoom + UI_ZOOM_STEP)} disabled={zoom >= UI_ZOOM_MAX}>A+</Button>
          <Button size="sm" variant="ghost" onClick={() => setUiZoom(1)} disabled={zoom === 1}>Reset</Button>
        </div>
      </Field>
    </Card>
  );
}
