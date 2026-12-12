import { useEffect, useState } from "react";
import { Slider } from "@/components/ui/controls";

/** Slider with a live local value; commits on release. Values in ms. */
export function CommitSlider({ value, min, max, step = 50, onCommit, format = (v) => `${(v / 1000).toFixed(2)}s`, disabled }: {
  value: number; min: number; max: number; step?: number; onCommit: (v: number) => void; format?: (v: number) => string; disabled?: boolean;
}) {
  const [v, setV] = useState(value);
  useEffect(() => setV(value), [value]);
  return (
    <div className="flex items-center gap-3">
      <Slider value={v} min={min} max={max} step={step} onChange={setV} onCommit={onCommit} disabled={disabled} />
      <span className="w-14 shrink-0 text-right text-xs text-muted tabular-nums">{format(v)}</span>
    </div>
  );
}
