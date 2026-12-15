import { create } from "zustand";
import type { AutoStep } from "@/ipc/types";

/** Results of the last Auto Edit run per project (from the `auto_edit_ready` event). */
export const useAutoEdit = create<{ results: Record<string, AutoStep[]>; setResult: (projectId: string, steps: AutoStep[]) => void }>((set) => ({
  results: {},
  setResult: (projectId, steps) => set((s) => ({ results: { ...s.results, [projectId]: steps } })),
}));
