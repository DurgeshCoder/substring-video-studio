import { create } from "zustand";
import { toast } from "sonner";
import { api } from "@/ipc/api";
import type { EngineStatus, Transcript } from "@/ipc/types";
import { errorMessage } from "@/lib/utils";
import { useEditor } from "@/stores/editor";

interface TranscriptStore {
  projectId: string | null;
  transcripts: Record<string, Transcript>;
  engine: EngineStatus | null;
  /** Anchor and current end of a word selection (same part). */
  selection: { assetId: string; anchor: string; end: string } | null;
  load: (projectId: string) => Promise<void>;
  checkEngine: () => Promise<void>;
  transcribe: (assetIds: string[], force: boolean) => Promise<void>;
  correct: (assetId: string, wordId: string, text: string) => Promise<void>;
  cut: (assetId: string, wordIds: string[]) => Promise<boolean>;
  select: (assetId: string, wordId: string, extend: boolean) => void;
  clearSelection: () => void;
}

export const useTranscripts = create<TranscriptStore>((set, get) => ({
  projectId: null,
  transcripts: {},
  engine: null,
  selection: null,

  load: async (projectId) => {
    try {
      const list = await api.getTranscripts(projectId);
      set({ projectId, transcripts: Object.fromEntries(list.map((t) => [t.assetId, t])) });
    } catch (e) {
      toast.error(errorMessage(e));
    }
  },
  checkEngine: async () => {
    try {
      set({ engine: await api.transcriptionStatus() });
    } catch (e) {
      toast.error(errorMessage(e));
    }
  },
  transcribe: async (assetIds, force) => {
    const p = useEditor.getState().project;
    if (!p || assetIds.length === 0) return;
    try {
      await api.startTranscription(p.id, assetIds, force);
      toast(`Transcribing ${assetIds.length} part(s) on this computer…`);
    } catch (e) {
      toast.error(errorMessage(e));
    }
  },
  correct: async (assetId, wordId, text) => {
    const p = useEditor.getState().project;
    if (!p) return;
    try {
      const t = await api.correctWord(p.id, assetId, wordId, text);
      set({ transcripts: { ...get().transcripts, [assetId]: t } });
      await useEditor.getState().refresh(); // speech suggestions are re-detected
    } catch (e) {
      toast.error(errorMessage(e));
    }
  },
  cut: async (assetId, wordIds) => {
    const { project, snapshot } = useEditor.getState();
    if (!project || !snapshot || wordIds.length === 0) return false;
    try {
      const s = await api.cutWords(project.id, assetId, wordIds, snapshot.seq);
      useEditor.setState({ snapshot: s });
      set({ selection: null });
      toast.success(`Cut ${wordIds.length} word(s). Undo (⌘Z) brings them back.`);
      return true;
    } catch (e) {
      if (typeof e === "object" && e && (e as { code?: string }).code === "STALE_REVISION") await useEditor.getState().refresh();
      toast.error(errorMessage(e));
      return false;
    }
  },
  select: (assetId, wordId, extend) => {
    const cur = get().selection;
    set({ selection: extend && cur && cur.assetId === assetId ? { ...cur, end: wordId } : { assetId, anchor: wordId, end: wordId } });
  },
  clearSelection: () => set({ selection: null }),
}));
