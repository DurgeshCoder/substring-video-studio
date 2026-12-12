import { toast } from "sonner";
import { uid } from "@/lib/utils";
import { useEditor } from "@/stores/editor";
import { removeOverlay } from "@/features/overlays/commit";
import { outputToSource } from "@/features/player/mix";

const MIN_PART_US = 500_000;

/** Splits the part under an output time. */
export async function splitAtOutput(outUs: number) {
  const s = useEditor.getState();
  const l = s.snapshot?.layout;
  if (!l) return;
  let idx = -1;
  for (let i = l.parts.length - 1; i >= 0; i--) if (outUs >= l.parts[i].outStartUs && outUs < l.parts[i].outEndUs) { idx = i; break; }
  if (idx < 0) return;
  const p = l.parts[idx];
  const at = Math.round(outputToSource(p, outUs));
  if (at - p.sourceInUs < MIN_PART_US || p.sourceOutUs - at < MIN_PART_US) {
    toast.warning("Too close to the edge of the part to split here.");
    return;
  }
  await s.edit({ type: "splitPart", partId: p.partId, atSourceUs: at, newPartId: uid() });
}

export const splitAtPlayhead = () => splitAtOutput(useEditor.getState().playheadUs);

export async function deleteSelection() {
  const s = useEditor.getState();
  const sel = s.selection;
  if (!sel) return;
  if (sel.type === "overlay") await removeOverlay(sel.id);
  else if (sel.type === "part") {
    if ((s.snapshot?.timeline.parts.length ?? 0) <= 1) {
      toast.warning("A lecture needs at least one part.");
      return;
    }
    if (await s.edit({ type: "deletePart", partId: sel.id })) {
      s.setSelection(null);
      toast("Part removed from the timeline (the recording is untouched). ⌘Z to undo.");
    }
  }
}
