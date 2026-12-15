import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { toast } from "sonner";
import { isTauri } from "@/ipc/api";
import type { AutoReady, Job } from "@/ipc/types";
import { useAutoEdit } from "@/stores/autoEdit";
import { useApp } from "@/stores/app";
import { useEditor } from "@/stores/editor";
import { useTranscripts } from "@/stores/transcript";

interface AnalysisReady { projectId: string; assetId: string }
interface AiReady { projectId: string; task: "content" | "fumbles"; message: string }

/** Subscribes to backend job/analysis events and keeps stores fresh. */
export function useBackendEvents() {
  useEffect(() => {
    if (!isTauri()) return;
    let refreshTimer: ReturnType<typeof setTimeout> | null = null;
    const scheduleRefresh = () => {
      if (refreshTimer) clearTimeout(refreshTimer);
      refreshTimer = setTimeout(() => void useEditor.getState().refresh(), 150);
    };
    const offs = [
      listen<Job>("job_progress", (e) => {
        const j = e.payload;
        const prev = useApp.getState().jobs[j.id];
        useApp.getState().upsertJob(j);
        const current = useEditor.getState().project?.id;
        if (j.projectId && j.projectId === current && (j.kind === "analysis" || j.kind === "transcription" || j.kind === "ai" || j.kind === "auto_edit") && prev?.status !== j.status) scheduleRefresh();
        if (prev && prev.status !== j.status && j.kind === "transcription") {
          if (j.status === "succeeded") toast.success("Transcription finished. Speech suggestions are in Review.");
          if (j.status === "failed") toast.error(`Transcription failed: ${j.error ?? "unknown error"}`);
        }
        if (prev && prev.status !== j.status && j.kind === "export") {
          if (j.status === "succeeded") toast.success("Export finished and validated.");
          if (j.status === "failed") toast.error(`Export failed: ${j.error ?? "unknown error"}`);
          if (j.status === "cancelled") toast("Export cancelled. No output was written.");
        }
      }),
      listen<AnalysisReady>("analysis_ready", (e) => {
        if (e.payload.projectId === useEditor.getState().project?.id) scheduleRefresh();
      }),
      listen<AnalysisReady>("transcript_ready", (e) => {
        if (e.payload.projectId === useEditor.getState().project?.id) {
          void useTranscripts.getState().load(e.payload.projectId);
          scheduleRefresh();
        }
      }),
      listen<AutoReady>("auto_edit_ready", (e) => {
        useAutoEdit.getState().setResult(e.payload.projectId, e.payload.steps);
        if (e.payload.projectId !== useEditor.getState().project?.id) return;
        scheduleRefresh();
        void useTranscripts.getState().load(e.payload.projectId);
        const bad = e.payload.steps.filter((s) => s.status === "failed" || s.status === "skipped").length;
        if (e.payload.steps.some((s) => s.status === "cancelled")) toast("Auto Edit cancelled. Finished steps are kept in Review.");
        else if (bad) toast.warning(`Auto Edit finished; ${bad} step(s) could not run. See Review.`, { duration: 8000 });
        else toast.success("Auto Edit finished. Review the edits and approve.", { duration: 8000 });
      }),
      listen<AiReady>("ai_ready", (e) => {
        if (e.payload.projectId !== useEditor.getState().project?.id) return;
        scheduleRefresh();
        toast(e.payload.message, { duration: 8000 });
      }),
    ];
    return () => {
      if (refreshTimer) clearTimeout(refreshTimer);
      offs.forEach((p) => void p.then((off) => off()));
    };
  }, []);
}
