import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { CheckCircle2, FolderOpen, KeyRound, Loader2, PlugZap, RefreshCw, Trash2, XCircle } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Field, Input, NumberInput, Row, Segmented, Select, Switch } from "@/components/ui/controls";
import { api } from "@/ipc/api";
import type { AiProvider, AiStatus, EngineStatus, Settings } from "@/ipc/types";
import { cn, errorMessage } from "@/lib/utils";

type Patch = <K extends keyof Settings>(k: K, v: Partial<Settings[K]>) => void;

function StatusBox({ ok, title, lines, action }: { ok: boolean; title: string; lines: (string | null | undefined)[]; action?: React.ReactNode }) {
  return (
    <div className={cn("flex items-start gap-2 rounded-md border p-3 text-xs", ok ? "border-keep/40 bg-keep/10" : "border-review/40 bg-review/10")}>
      {ok ? <CheckCircle2 className="size-4 shrink-0 text-keep" /> : <XCircle className="size-4 shrink-0 text-review" />}
      <div className="min-w-0 flex-1 space-y-0.5">
        <div className="font-medium">{title}</div>
        {lines.filter(Boolean).map((l) => <div key={l} className="break-all text-muted">{l}</div>)}
      </div>
      {action}
    </div>
  );
}

export function TranscriptionSettings({ s, patch, Card }: { s: Settings; patch: Patch; Card: React.ComponentType<{ title: string; hint?: string; children: React.ReactNode }> }) {
  const [st, setSt] = useState<EngineStatus | null>(null);
  const check = () => api.transcriptionStatus().then(setSt, (e) => toast.error(errorMessage(e)));
  useEffect(() => { void check(); }, []);
  const t = s.transcription;
  return (
    <Card title="Transcription" hint="Speech recognition runs on this computer with whisper.cpp. Audio never leaves your Mac. Transcripts power word cuts, filler/retake suggestions, captions and the AI assistant.">
      {st && (
        <StatusBox ok={st.ok} title={st.message} lines={[st.whisperPath && `Engine: ${st.whisperPath}`, st.modelName && `Model: ${st.modelName} (${st.wordTiming === "dtw" ? "precise word timing" : "approximate word timing"})`, `Models folder: ${st.modelsDir}`]}
          action={<Button size="sm" variant="ghost" onClick={() => void check()}><RefreshCw /> Re-check</Button>} />
      )}
      <Field label="Language" hint="Auto detects per part. Hinglish lectures usually work best on Auto or Hindi.">
        <Segmented value={t.language} onChange={(v) => patch("transcription", { language: v })} options={[{ value: "auto", label: "Auto" }, { value: "en", label: "English" }, { value: "hi", label: "Hindi" }]} />
      </Field>
      <Field label="Technical vocabulary" hint="Words the recognizer should spell exactly (comma-separated). Changing it re-transcribes on the next run.">
        <textarea value={t.vocabulary} maxLength={1000} rows={3} onChange={(e) => patch("transcription", { vocabulary: e.target.value })}
          className="w-full rounded-md border border-border bg-bg p-2 text-[13px] text-fg focus:border-accent focus:outline-none" />
      </Field>
      <Field label="Filler words" hint="Suggested for removal in Review (comma-separated). Never auto-cut.">
        <Input value={t.fillerWords.join(", ")} onChange={(e) => patch("transcription", { fillerWords: e.target.value.split(",").map((x) => x.trim()).filter(Boolean) })} />
      </Field>
      <div className="grid grid-cols-2 gap-4">
        <Field label="CPU threads"><NumberInput value={t.threads} min={1} max={32} onChange={(v) => patch("transcription", { threads: Math.round(v) })} /></Field>
        <Field label="Model file (optional)" hint="Empty = best model in the models folder">
          <div className="flex gap-1">
            <Input readOnly value={t.modelPath ?? ""} placeholder="Automatic" className="flex-1" />
            <Button size="icon-sm" variant="ghost" aria-label="Choose model" onClick={async () => {
              const f = await open({ title: "Choose a ggml model", filters: [{ name: "ggml model", extensions: ["bin"] }] });
              if (typeof f === "string") patch("transcription", { modelPath: f });
            }}><FolderOpen /></Button>
            {t.modelPath && <Button size="icon-sm" variant="ghost" aria-label="Automatic model" onClick={() => patch("transcription", { modelPath: null })}><XCircle /></Button>}
          </div>
        </Field>
      </div>
      <Field label="whisper-cli path (optional)" hint="Empty = detect (Homebrew: brew install whisper-cpp)">
        <Input value={t.whisperPath ?? ""} placeholder="/opt/homebrew/bin/whisper-cli" onChange={(e) => patch("transcription", { whisperPath: e.target.value || null })} />
      </Field>
    </Card>
  );
}

const PROVIDERS: { value: AiProvider; label: string }[] = [
  { value: "none", label: "Off" },
  { value: "ollama", label: "Ollama (local)" },
  { value: "anthropic", label: "Claude (Anthropic)" },
  { value: "openai", label: "OpenAI" },
  { value: "gemini", label: "Google Gemini" },
];
const CLAUDE_MODELS = [
  { value: "claude-opus-5-5", label: "Claude Opus 5.5 — best quality", hint: "$4 / $20 per M tokens" },
  { value: "claude-sonnet-5-5", label: "Claude Sonnet 5.5 — balanced", hint: "$2 / $10" },
  { value: "claude-haiku-5-5", label: "Claude Haiku 5.5 — cheapest", hint: "$0.10 / $0.50" },
];

export function AiSettings({ s, saved, patch, Card }: { s: Settings; saved: Settings | null; patch: Patch; Card: React.ComponentType<{ title: string; hint?: string; children: React.ReactNode }> }) {
  const a = s.ai;
  const [st, setSt] = useState<AiStatus | null>(null);
  const [key, setKey] = useState("");
  const [testing, setTesting] = useState(false);
  const [ollama, setOllama] = useState<string[] | null>(null);
  const cloud = a.provider === "anthropic" || a.provider === "openai" || a.provider === "gemini";
  const unsaved = JSON.stringify(saved?.ai) !== JSON.stringify(a);
  const refresh = () => api.aiStatus().then(setSt, (e) => toast.error(errorMessage(e)));
  useEffect(() => { void refresh(); }, [saved]);
  useEffect(() => {
    if (a.provider === "ollama") api.listOllamaModels().then(setOllama, () => setOllama([]));
  }, [a.provider, a.baseUrl]);

  return (
    <Card title="AI assistant" hint="Optional. Writes titles, descriptions, tags, summaries, quizzes and chapter titles, and proposes fumbles to review. Only transcript text is sent — never audio or video — and only to the provider you choose. Nothing it suggests is applied without your approval.">
      <Field label="Provider">
        <Select value={a.provider} options={PROVIDERS} onChange={(v) => patch("ai", { provider: v, model: v === "anthropic" ? "claude-opus-5-5" : v === a.provider ? a.model : "" })} />
      </Field>
      {a.provider === "anthropic" && (
        <Field label="Model"><Select value={a.model || "claude-opus-5-5"} options={CLAUDE_MODELS} onChange={(v) => patch("ai", { model: v })} /></Field>
      )}
      {(a.provider === "openai" || a.provider === "gemini") && (
        <Field label="Model name" hint="Exactly as the provider names it. Cost estimates use a conservative placeholder price for these.">
          <Input value={a.model} onChange={(e) => patch("ai", { model: e.target.value.trim() })} placeholder={a.provider === "openai" ? "e.g. your OpenAI model id" : "e.g. your Gemini model id"} />
        </Field>
      )}
      {a.provider === "ollama" && (
        <>
          <Field label="Ollama address" hint="Must be on this computer (localhost)."><Input value={a.baseUrl} onChange={(e) => patch("ai", { baseUrl: e.target.value.trim() })} /></Field>
          <Field label="Model" hint={ollama && ollama.length === 0 ? "Ollama is not running or has no models (ollama pull <model>)." : "Larger models give better results; small ones may invent tags or quiz answers."}>
            {ollama && ollama.length > 0
              ? <Select value={a.model || ollama[0]} options={ollama.map((m) => ({ value: m, label: m }))} onChange={(v) => patch("ai", { model: v })} />
              : <Input value={a.model} onChange={(e) => patch("ai", { model: e.target.value.trim() })} placeholder="qwen3.5:2b" />}
          </Field>
        </>
      )}
      {cloud && (
        <>
          <Field label="API key" hint="Stored in the macOS Keychain (Windows: Credential Manager) — never in the project database, settings file or logs.">
            <div className="flex gap-2">
              <Input type="password" value={key} autoComplete="off" spellCheck={false} placeholder={st?.hasKey && st.provider === a.provider ? "•••••••• saved — paste to replace" : "Paste your API key"} onChange={(e) => setKey(e.target.value)} />
              <Button disabled={!key.trim()} onClick={async () => {
                try { setSt(await api.setAiKey(a.provider, key)); setKey(""); toast.success("Key saved to the Keychain"); } catch (e) { toast.error(errorMessage(e)); }
              }}><KeyRound /> Save key</Button>
              {st?.hasKey && st.provider === a.provider && (
                <Button variant="ghost" onClick={async () => { try { setSt(await api.deleteAiKey(a.provider)); toast("Key removed"); } catch (e) { toast.error(errorMessage(e)); } }}><Trash2 /></Button>
              )}
            </div>
          </Field>
          <Row label="Allow sending transcript text to this provider" hint="Required for cloud AI. Turn off any time; nothing is sent while off.">
            <Switch checked={a.allowCloud} onChange={(v) => patch("ai", { allowCloud: v })} />
          </Row>
          <Field label="Cost limit per AI run" hint="Each request is checked against a worst-case estimate before it is sent; the run stops instead of going over.">
            <NumberInput value={a.maxCostUsd} min={0} max={100} step={0.25} suffix="USD" onChange={(v) => patch("ai", { maxCostUsd: Math.max(0, Math.min(100, v)) })} />
          </Field>
        </>
      )}
      {a.provider !== "none" && (
        <Field label="Timeout per request"><NumberInput value={a.timeoutSecs} min={10} max={600} step={10} suffix="s" onChange={(v) => patch("ai", { timeoutSecs: Math.round(v) })} /></Field>
      )}
      {st && a.provider !== "none" && (
        <StatusBox ok={st.ready && !unsaved} title={unsaved ? "Save settings to apply these changes" : st.message}
          lines={[st.spentUsd > 0 ? `Estimated spend so far: $${st.spentUsd.toFixed(3)} (${st.inputTokens.toLocaleString()} in / ${st.outputTokens.toLocaleString()} out tokens)` : null]}
          action={<Button size="sm" variant="ghost" disabled={!st.ready || unsaved || testing} onClick={async () => {
            setTesting(true);
            try { toast.success(await api.testAi()); void refresh(); } catch (e) { toast.error(errorMessage(e)); } finally { setTesting(false); }
          }}>{testing ? <Loader2 className="animate-spin" /> : <PlugZap />} Test</Button>} />
      )}
    </Card>
  );
}
