import { toast } from "sonner";
import { uid } from "@/lib/utils";
import { fpsOf, snapToFrame, useEditor } from "@/stores/editor";
import { removeOverlay } from "@/features/overlays/commit";
import { removeMusic } from "@/features/music/music";
import { outputToSource } from "@/features/player/mix";

const MIN_PART_US = 500_000;

/** Splits the part under an output time (snapped to the nearest frame). */
export async function splitAtOutput(rawUs: number) {
  const s = useEditor.getState();
  const l = s.snapshot?.layout;
  if (!l) return;
  const outUs = snapToFrame(rawUs, fpsOf(s));
  let idx = -1;
  for (let i = l.parts.length - 1; i >= 0; i--) if (outUs >= l.parts[i].outStartUs && outUs < l.parts[i].outEndUs) { idx = i; break; }
  if (idx < 0) return;
  const p = l.parts[idx];
  const at = Math.round(outputToSource(p, outUs));
  if (at - p.sourceInUs < MIN_PART_US || p.sourceOutUs - at < MIN_PART_US) {
    toast.warning("Too close to the edge of the part to split here.");
    return;
  }
  const newPartId = uid();
  if (await s.edit({ type: "splitPart", partId: p.partId, atSourceUs: at, newPartId })) {
    // Keep working on the right-hand piece, like most editors.
    s.setSelection({ type: "part", id: newPartId });
  }
}

/** Part-level editing used by the timeline context menu and the inspector. */
export async function duplicatePart(partId: string) {
  const s = useEditor.getState();
  const newPartId = uid();
  if (await s.edit({ type: "duplicatePart", partId, newPartId })) s.setSelection({ type: "part", id: newPartId });
}

export async function movePart(partId: string, dir: -1 | 1) {
  const s = useEditor.getState();
  const ids = s.snapshot?.timeline.parts.map((p) => p.id) ?? [];
  const i = ids.indexOf(partId), j = i + dir;
  if (i < 0 || j < 0 || j >= ids.length) return;
  [ids[i], ids[j]] = [ids[j], ids[i]];
  await s.edit({ type: "reorderParts", partIds: ids });
}

export const setPartSpeed = (partId: string, speed: number) => useEditor.getState().edit({ type: "setPartSpeed", partId, speed });
export const setPartVolume = (partId: string, volume: number) => useEditor.getState().edit({ type: "setPartVolume", partId, volume });

export const splitAtPlayhead = () => splitAtOutput(useEditor.getState().playheadUs);

export async function deleteSelection() {
  const s = useEditor.getState();
  const sel = s.selection;
  if (!sel) return;
  if (sel.type === "overlay") await removeOverlay(sel.id);
  else if (sel.type === "music") await removeMusic(sel.id);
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
