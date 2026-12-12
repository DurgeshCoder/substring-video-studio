import { useEffect, useState } from "react";
import { Input } from "@/components/ui/controls";
import { cn, parseTimecode } from "@/lib/utils";

/** Seconds field (accepts 12.5, 1:02, 00:01:02:15); commits on Enter/blur. */
export function TimeInput({ us, onCommit, className, fps = 30 }: { us: number; onCommit: (us: number) => void; className?: string; fps?: number }) {
  const fmt = (v: number) => (v / 1e6).toFixed(2);
  const [text, setText] = useState(fmt(us));
  const [bad, setBad] = useState(false);
  useEffect(() => setText(fmt(us)), [us]);
  const commit = () => {
    const v = parseTimecode(text, fps);
    if (v === null || v < 0) { setBad(true); return; }
    setBad(false);
    if (v !== us) onCommit(v);
  };
  return (
    <div className={cn("relative", className)}>
      <Input value={text} onChange={(e) => setText(e.target.value)} onBlur={commit} onKeyDown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
        className={cn("pr-6 text-right font-mono tabular-nums", bad && "border-remove")} />
      <span className="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 text-[10px] text-faint">s</span>
    </div>
  );
}
