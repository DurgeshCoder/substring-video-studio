import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { toast } from "sonner";
import { isTauri } from "@/ipc/api";
import type { Job } from "@/ipc/types";
import { useApp } from "@/stores/app";
import { useEditor } from "@/stores/editor";

interface AnalysisReady { projectId: string; assetId: string }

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
        if (j.projectId && j.projectId === current && j.kind === "analysis" && prev?.status !== j.status) scheduleRefresh();
        if (prev && prev.status !== j.status && j.kind === "export") {
          if (j.status === "succeeded") toast.success("Export finished and validated.");
          if (j.status === "failed") toast.error(`Export failed: ${j.error ?? "unknown error"}`);
          if (j.status === "cancelled") toast("Export cancelled. No output was written.");
        }
      }),
      listen<AnalysisReady>("analysis_ready", (e) => {
        if (e.payload.projectId === useEditor.getState().project?.id) scheduleRefresh();
      }),
    ];
    return () => {
      if (refreshTimer) clearTimeout(refreshTimer);
      offs.forEach((p) => void p.then((off) => off()));
    };
  }, []);
}
