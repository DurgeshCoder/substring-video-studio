import * as M from "@radix-ui/react-dropdown-menu";
import { ArrowLeft, ArrowRight, Copy, Gauge, Scissors, Trash2, Volume2, VolumeX } from "lucide-react";
import { create } from "zustand";
import { MenuItem, MenuLabel, MenuSeparator, MenuSub } from "@/components/ui/menu";
import { useEditor } from "@/stores/editor";
import { removeOverlay } from "@/features/overlays/commit";
import { runCommand } from "@/features/editor/commands";
import { deleteSelection, duplicatePart, movePart, setPartSpeed, setPartVolume, splitAtOutput } from "./actions";

type Target = { type: "part"; id: string; atUs: number } | { type: "overlay"; id: string };
interface MenuState { x: number; y: number; target: Target | null; open: (x: number, y: number, t: Target) => void; close: () => void }

export const useTimelineMenu = create<MenuState>((set) => ({
  x: 0, y: 0, target: null,
  open: (x, y, target) => set({ x, y, target }),
  close: () => set({ target: null }),
}));

const SPEEDS = [1, 1.25, 1.5, 2, 3, 4];
const VOLUMES = [0.5, 1, 1.5, 2];

/** Right-click menu for parts and overlays on the timeline (one instance). */
export function TimelineContextMenu() {
  const { x, y, target, close } = useTimelineMenu();
  const parts = useEditor((s) => s.snapshot?.timeline.parts ?? []);
  const part = target?.type === "part" ? parts.find((p) => p.id === target.id) : undefined;
  const index = part ? parts.indexOf(part) : -1;
  return (
    <M.Root open={!!target} onOpenChange={(o) => { if (!o) close(); }} modal={false}>
      <M.Trigger asChild><span className="pointer-events-none fixed size-0" style={{ left: x, top: y }} /></M.Trigger>
      <M.Portal>
        <M.Content align="start" sideOffset={2} className="z-[60] min-w-56 rounded-lg border border-border-strong bg-panel p-1 text-[13px] text-fg shadow-2xl"
          onCloseAutoFocus={(e) => e.preventDefault()}>
          {target?.type === "part" && part && <>
            <MenuLabel>Part {index + 1}</MenuLabel>
            <MenuItem icon={<Scissors />} onSelect={() => void splitAtOutput(target.atUs)}>Split here</MenuItem>
            <MenuItem icon={<Scissors />} k="split" onSelect={() => runCommand("split")}>Split at playhead</MenuItem>
            <MenuItem icon={<Copy />} k="duplicate" onSelect={() => void duplicatePart(part.id)}>Duplicate</MenuItem>
            <MenuSeparator />
            <MenuItem icon={<ArrowLeft />} disabled={index <= 0} onSelect={() => void movePart(part.id, -1)}>Move earlier</MenuItem>
            <MenuItem icon={<ArrowRight />} disabled={index >= parts.length - 1} onSelect={() => void movePart(part.id, 1)}>Move later</MenuItem>
            <MenuSeparator />
            <MenuSub label={`Speed · ${part.speed}×`} icon={<Gauge />}>
              {SPEEDS.map((v) => <MenuItem key={v} checked={part.speed === v} onSelect={() => void setPartSpeed(part.id, v)}>{v === 1 ? "Normal (1×)" : `${v}× faster`}</MenuItem>)}
            </MenuSub>
            <MenuSub label={part.volume === 0 ? "Audio · muted" : `Audio · ${Math.round(part.volume * 100)}%`} icon={part.volume === 0 ? <VolumeX /> : <Volume2 />}>
              <MenuItem icon={<VolumeX />} checked={part.volume === 0} onSelect={() => void setPartVolume(part.id, part.volume === 0 ? 1 : 0)}>{part.volume === 0 ? "Unmute" : "Mute"}</MenuItem>
              <MenuSeparator />
              {VOLUMES.map((v) => <MenuItem key={v} checked={part.volume === v} onSelect={() => void setPartVolume(part.id, v)}>{Math.round(v * 100)}%</MenuItem>)}
            </MenuSub>
            <MenuSeparator />
            <MenuItem icon={<Trash2 />} k="delete" disabled={parts.length <= 1} onSelect={() => void deleteSelection()}>Delete part</MenuItem>
          </>}
          {target?.type === "overlay" && <>
            <MenuLabel>Overlay</MenuLabel>
            <MenuItem icon={<Copy />} k="duplicate" onSelect={() => runCommand("duplicate")}>Duplicate</MenuItem>
            <MenuItem k="copy" onSelect={() => runCommand("copy")}>Copy</MenuItem>
            <MenuItem k="cut" onSelect={() => runCommand("cut")}>Cut</MenuItem>
            <MenuSeparator />
            <MenuItem icon={<Trash2 />} k="delete" onSelect={() => void removeOverlay(target.id)}>Delete overlay</MenuItem>
          </>}
        </M.Content>
      </M.Portal>
    </M.Root>
  );
}
