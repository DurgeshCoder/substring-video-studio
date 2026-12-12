import { Image as ImageIcon, Type } from "lucide-react";
import { useDnd } from "@/lib/dnd";

export function DragGhost() {
  const p = useDnd((s) => s.payload);
  const x = useDnd((s) => s.x);
  const y = useDnd((s) => s.y);
  if (!p) return null;
  return (
    <div className="pointer-events-none fixed z-[100] flex items-center gap-1.5 rounded-md border border-overlay/60 bg-overlay/25 px-2 py-1 text-xs font-medium text-fg shadow-lg backdrop-blur"
      style={{ left: x + 12, top: y + 12 }}>
      {p.kind === "image" ? <ImageIcon className="size-3.5" /> : <Type className="size-3.5" />}
      {p.label}
      <span className="text-muted">— drop on preview or timeline</span>
    </div>
  );
}
