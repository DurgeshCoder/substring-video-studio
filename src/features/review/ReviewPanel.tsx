import { useState } from "react";
import { Check, CheckCheck, FastForward, Lock, ScanEye, Scissors, ShieldCheck, Trash2, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Badge, Input, SectionTitle, Switch } from "@/components/ui/controls";
import { Tip } from "@/components/ui/tooltip";
import { SPEECH_KINDS, type Suggestion } from "@/ipc/types";
import { cn, duration } from "@/lib/utils";
import { useEditor } from "@/stores/editor";
import { useApp } from "@/stores/app";
import { sourceToOutput } from "@/features/player/mix";
import { protectionFor } from "@/lib/protection";
import { AutoEditCard } from "@/features/auto/AutoEditCard";

const KIND_LABEL: Record<Suggestion["kind"], string> = {
  trim_start: "Silent start", trim_end: "Silent end", silent_gap: "Silent pause",
  filler: "Filler", repeat: "Repeated word", retake: "Retake", ai_cut: "AI: possible fumble",
};
const isSpeech = (s: Suggestion) => SPEECH_KINDS.includes(s.kind);

/** What approving a pause does, from Settings → Silent pauses. */
export function usePauseAction() {
  const g = useApp((s) => s.settings?.gaps);
  const speed = g?.action === "speed";
  return { speed, factor: g?.speed ?? 4, label: speed ? `Speed ${g?.speed ?? 4}×` : "Cut" };
}

function outTimeOf(s: Suggestion): number | null {
  const st = useEditor.getState();
  const parts = st.snapshot?.layout.parts.filter((p) => p.assetId === s.assetId) ?? [];
  if (s.kind === "silent_gap" || isSpeech(s)) {
    const p = parts.find((q) => s.startUs >= q.sourceInUs && s.startUs < q.sourceOutUs) ?? parts.find((q) => s.endUs > q.sourceInUs && s.endUs <= q.sourceOutUs);
    return p ? sourceToOutput(p, Math.max(s.startUs, p.sourceInUs)) : null;
  }
  const part = s.kind === "trim_start" ? parts[0] : parts[parts.length - 1];
  if (!part) return null;
  const src = s.kind === "trim_start" ? Math.max(s.endUs, part.sourceInUs) : Math.min(s.startUs, part.sourceOutUs);
  return sourceToOutput(part, src);
}

export function SuggestionCard({ s, compact }: { s: Suggestion; compact?: boolean }) {
  const resolve = useEditor((st) => st.resolve);
  const asset = useEditor((st) => st.assets.find((a) => a.id === s.assetId));
  const setPlayhead = useEditor((st) => st.setPlayhead);
  const setSelection = useEditor((st) => st.setSelection);
  const parts = useEditor((st) => st.snapshot?.timeline.parts ?? []);
  const action = usePauseAction();
  const prot = useEditor((st) => (s.status === "pending" ? protectionFor(s, st.protections) : undefined));
  const gap = s.kind === "silent_gap";
  const speech = isSpeech(s);
  const removed = typeof s.evidence?.removedText === "string" ? s.evidence.removedText : null;
  const kept = typeof s.evidence?.keptText === "string" && s.evidence.keptText ? s.evidence.keptText : null;
  const len = s.endUs - s.startUs;
  const screen = s.evidence?.screen as { maxChangedTiles?: number; active?: boolean } | null | undefined;
  const changed = screen?.active ? (screen.maxChangedTiles ?? 0) : 0;
  return (
    <div className={cn("rounded-lg border p-2.5", s.needsReview ? "border-review/40 bg-review/5" : "border-border bg-raised/50", s.status !== "pending" && "opacity-60")}>
      <div className="flex items-center gap-2">
        <span className={cn("size-2 rounded-full", s.needsReview ? "bg-review" : "bg-remove")} />
        <span className="text-xs font-medium">{KIND_LABEL[s.kind]} · {(len / 1e6).toFixed(2)}s</span>
        <span className="flex-1" />
        {prot ? <Badge tone="keep">Protected</Badge> : s.status === "pending" ? (s.needsReview ? <Badge tone="review">Needs review</Badge> : <Badge tone="remove">Safe to trim</Badge>) : <Badge tone={s.status === "approved" ? "keep" : "neutral"}>{s.status}</Badge>}
      </div>
      {!compact && <div className="mt-1 truncate text-[11px] text-muted">{asset?.displayName}</div>}
      {speech && removed && (
        <div className="mt-1.5 rounded bg-bg/60 px-2 py-1 text-[12px] leading-snug">
          <span className="text-remove line-through decoration-remove/60">{removed}</span>
          {kept && <span className="text-keep"> → {kept}</span>}
        </div>
      )}
      <div className="mt-1 text-[11px] text-muted">{s.reason}</div>
      {prot && <div className="mt-1 text-[11px] text-keep">Kept: overlaps a protected range ({prot.reason}). Remove the protection to change it.</div>}
      {changed > 0 && !gap && <div className="mt-1 text-[11px] text-review">Screen activity in this range ({changed} changed areas) — watch it before trimming.</div>}
      <div className="mt-1 text-[10px] text-faint tabular-nums">source {duration(s.startUs, true)} – {duration(s.endUs, true)}</div>
      <div className="mt-2 flex gap-1.5">
        <Button size="sm" variant="ghost" onClick={() => {
          const t = outTimeOf(s);
          const part = parts.find((p) => p.assetId === s.assetId);
          if (part) setSelection({ type: "part", id: part.id });
          if (t !== null) setPlayhead(Math.max(0, t - (s.kind === "trim_end" ? 2_000_000 : gap ? 1_000_000 : 0)));
        }}><ScanEye /> Show</Button>
        <span className="flex-1" />
        {s.status === "pending" && <>
          <Button size="sm" variant="ghost" onClick={() => void resolve(s.id, false)}><X /> Keep</Button>
          {prot ? null : speech
            ? <Button size="sm" variant="success" onClick={() => void resolve(s.id, true)}><Scissors /> Cut</Button>
            : gap
            ? <Button size="sm" variant="success" onClick={() => void resolve(s.id, true)}>{action.speed ? <FastForward /> : <Scissors />} {action.label}</Button>
            : <Button size="sm" variant="success" onClick={() => void resolve(s.id, true)}><Check /> Trim</Button>}
        </>}
      </div>
    </div>
  );
}

export function ReviewPanel() {
  const suggestions = useEditor((s) => s.suggestions);
  const approveAll = useEditor((s) => s.approveAll);
  const assets = useEditor((s) => s.assets);
  const approvePauses = useEditor((s) => s.approvePauses);
  const setRoute = useApp((s) => s.go);
  const action = usePauseAction();
  const gapsOn = useApp((s) => s.settings?.gaps.detect ?? true);
  const [confirmAll, setConfirmAll] = useState(false);
  const [confirmSpeech, setConfirmSpeech] = useState(false);
  const protections = useEditor((s) => s.protections);
  const pendingAll = suggestions.filter((s) => s.status === "pending");
  const pending = pendingAll.filter((s) => s.kind === "trim_start" || s.kind === "trim_end");
  const speech = pendingAll.filter(isSpeech);
  const pauses = pendingAll.filter((s) => s.kind === "silent_gap");
  const openPauses = pauses.filter((s) => !protectionFor(s, protections));
  const pauseUs = openPauses.reduce((n, s) => n + (s.endUs - s.startUs), 0);
  const openSpeech = speech.filter((s) => !protectionFor(s, protections));
  const speechUs = openSpeech.reduce((n, s) => n + (s.endUs - s.startUs), 0);
  const safe = pending.filter((s) => !s.needsReview && !protectionFor(s, protections));
  const done = suggestions.filter((s) => s.status !== "pending" && s.status !== "stale");
  const failed = assets.filter((a) => a.analysisStatus === "failed");
  const lowContrast = assets.filter((a) => a.analysis && a.analysis.levels && !a.analysis.levels.reliable);

  return (
    <div className="space-y-4 p-3">
      <AutoEditCard />
      <div className="rounded-lg border border-border bg-raised/50 p-3">
        <div className="text-[13px] font-medium">Edge trims</div>
        <p className="mt-1 text-[11px] text-muted">Only the silent start and end of each part is suggested. Speech, typing and screen activity are protected — anything uncertain is marked for review and kept until you decide.</p>
        <Button variant="primary" size="sm" className="mt-3 w-full" disabled={safe.length === 0} onClick={() => void approveAll()}><CheckCheck /> Approve {safe.length} safe trim{safe.length === 1 ? "" : "s"}</Button>
      </div>

      {failed.map((a) => <div key={a.id} className="rounded-md border border-remove/40 bg-remove/10 p-2 text-[11px] text-remove">Analysis failed for {a.displayName}. The part is kept whole.</div>)}
      {lowContrast.map((a) => <div key={a.id} className="rounded-md border border-review/40 bg-review/10 p-2 text-[11px] text-review">{a.displayName}: speech and background noise are too close to tell apart. Trims are marked for review.</div>)}

      <section>
        <SectionTitle>Edge trims ({pending.length})</SectionTitle>
        {pending.length === 0 ? <p className="text-xs text-faint">Nothing to review.</p> : <div className="space-y-2">{pending.map((s) => <SuggestionCard key={s.id} s={s} />)}</div>}
      </section>

      <section>
        <SectionTitle>Silent pauses ({pauses.length})</SectionTitle>
        <div className="mb-2 rounded-lg border border-review/30 bg-review/5 p-2.5 text-[11px] text-muted">
          Stretches with no speech inside a part (for example typing without talking). Nothing changes until you approve. Approving will{" "}
          <b className="text-fg">{action.speed ? `play it ${action.factor}× faster` : "cut it out"}</b>; a short pause is kept around the words.{" "}
          <button className="text-accent hover:underline" onClick={() => setRoute("settings")}>Change in Settings</button>
          {openPauses.length > 1 && (
            <Button size="sm" variant={confirmAll ? "danger" : "secondary"} className="mt-2 w-full"
              onBlur={() => setConfirmAll(false)}
              onClick={() => {
                if (!confirmAll) { setConfirmAll(true); return; }
                setConfirmAll(false);
                void approvePauses(openPauses.map((s) => s.id));
              }}>
              {action.speed ? <FastForward /> : <Scissors />}
              {confirmAll ? `Click again: ${action.speed ? "speed up" : "cut"} all ${openPauses.length} (${duration(pauseUs, true)})` : `${action.speed ? "Speed up" : "Cut"} all ${openPauses.length} unprotected pauses…`}
            </Button>
          )}
        </div>
        {!gapsOn ? <p className="text-xs text-faint">Pause detection is off in Settings.</p>
          : pauses.length === 0 ? <p className="text-xs text-faint">No long pauses found.</p>
          : <div className="space-y-2">{pauses.map((s) => <SuggestionCard key={s.id} s={s} />)}</div>}
      </section>
      <section>
        <SectionTitle>Speech edits ({speech.length})</SectionTitle>
        <div className="mb-2 rounded-lg border border-review/30 bg-review/5 p-2.5 text-[11px] text-muted">
          From the transcript: fillers (um, uh), accidentally repeated words, and retakes where you corrected yourself. AI suggestions appear here too when you run the AI fumble review. Each is a proposal: listen with Show, then Cut or Keep. Undo (⌘Z) restores any cut.
          {openSpeech.length > 1 && (
            <Button size="sm" variant={confirmSpeech ? "danger" : "secondary"} className="mt-2 w-full"
              onBlur={() => setConfirmSpeech(false)}
              onClick={() => {
                if (!confirmSpeech) { setConfirmSpeech(true); return; }
                setConfirmSpeech(false);
                void approvePauses(openSpeech.map((s) => s.id));
              }}>
              <Scissors />
              {confirmSpeech ? `Click again: cut all ${openSpeech.length} (${duration(speechUs, true)})` : `Cut all ${openSpeech.length} speech edits…`}
            </Button>
          )}
        </div>
        {speech.length === 0 ? <p className="text-xs text-faint">Nothing found yet — transcribe the parts in the Text tab.</p>
          : <div className="space-y-2">{speech.map((s) => <SuggestionCard key={s.id} s={s} />)}</div>}
      </section>
      <ProtectedSection />
      {done.length > 0 && (
        <section>
          <SectionTitle>Resolved ({done.length})</SectionTitle>
          <div className="space-y-2">{done.map((s) => <SuggestionCard key={s.id} s={s} />)}</div>
        </section>
      )}
      <section>
        <SectionTitle>Later builds</SectionTitle>
        <Tip content="Requires measured qualification on your lectures — later build">
          <div className="flex cursor-not-allowed items-center justify-between rounded-md border border-border px-2 py-2 text-[11px] text-faint opacity-60">
            <span className="flex items-center gap-2"><Lock className="size-3" /> Qualified Auto mode</span>
            <Switch checked={false} onChange={() => {}} disabled />
          </div>
        </Tip>
      </section>
    </div>
  );
}

/** Creator-marked ranges that suggestions may never remove or speed up (e.g. silent coding, a slide to read). */
function ProtectedSection() {
  const protections = useEditor((s) => s.protections);
  const assets = useEditor((s) => s.assets);
  const inUs = useEditor((s) => s.inUs);
  const outUs = useEditor((s) => s.outUs);
  const protectInOut = useEditor((s) => s.protectInOut);
  const removeProtection = useEditor((s) => s.removeProtection);
  const [reason, setReason] = useState("Silent coding");
  const ok = inUs !== null && outUs !== null && outUs > inUs;
  return (
    <section>
      <SectionTitle>Protected ranges ({protections.length})</SectionTitle>
      <div className="mb-2 rounded-lg border border-keep/30 bg-keep/5 p-2.5 text-[11px] text-muted">
        Mark In (I) and Out (O) on the timeline around content that must stay — silent coding, a diagram, output on screen. Suggestions inside it are kept, also after re-analysis. Your own manual edits are not blocked.
        <div className="mt-2 flex gap-1.5">
          <Input value={reason} maxLength={200} onChange={(e) => setReason(e.target.value)} aria-label="Reason" className="h-7 flex-1 text-[12px]" />
          <Tip content={ok ? `Protect ${duration(outUs! - inUs!, true)}` : "Set In and Out marks first (I / O)"}>
            <span><Button size="sm" variant="success" disabled={!ok || !reason.trim()} onClick={() => void protectInOut(reason)}><ShieldCheck /> Protect In→Out</Button></span>
          </Tip>
        </div>
      </div>
      {protections.length > 0 && (
        <div className="space-y-1">
          {protections.map((p) => (
            <div key={p.id} className="flex items-center gap-2 rounded-md border border-keep/30 px-2 py-1.5 text-[11px]">
              <ShieldCheck className="size-3.5 shrink-0 text-keep" />
              <div className="min-w-0 flex-1">
                <div className="truncate">{p.reason}</div>
                <div className="truncate text-[10px] text-faint tabular-nums">{assets.find((a) => a.id === p.assetId)?.displayName} · {duration(p.startUs, true)} – {duration(p.endUs, true)}</div>
              </div>
              <Tip content="Remove protection"><button aria-label="Remove protection" className="rounded p-1 text-faint hover:bg-hover hover:text-remove [&_svg]:size-3.5" onClick={() => void removeProtection(p.id)}><Trash2 /></button></Tip>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
