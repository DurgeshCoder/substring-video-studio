import * as S from "@radix-ui/react-slider";
import * as Sw from "@radix-ui/react-switch";
import * as Sel from "@radix-ui/react-select";
import { Check, ChevronDown } from "lucide-react";
import { forwardRef, type InputHTMLAttributes, type ReactNode } from "react";
import { cn } from "@/lib/utils";

export const Input = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement>>(({ className, ...p }, ref) => (
  <input ref={ref} className={cn("h-8 w-full rounded-md border border-border bg-bg px-2.5 text-[13px] text-fg placeholder:text-faint focus:border-accent focus:outline-none disabled:opacity-50", className)} {...p} />
));
Input.displayName = "Input";

export function Field({ label, hint, children, className }: { label: string; hint?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <label className={cn("flex flex-col gap-1.5", className)}>
      <span className="text-[11px] font-medium uppercase tracking-wide text-faint">{label}</span>
      {children}
      {hint && <span className="text-[11px] text-faint">{hint}</span>}
    </label>
  );
}

export function Row({ label, children, hint }: { label: string; children: ReactNode; hint?: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-3 py-1">
      <div className="min-w-0">
        <div className="text-[12px] text-muted">{label}</div>
        {hint && <div className="text-[11px] text-faint">{hint}</div>}
      </div>
      <div className="flex shrink-0 items-center gap-2">{children}</div>
    </div>
  );
}

export function Slider({ value, min, max, step = 1, onChange, onCommit, className, disabled }: {
  value: number; min: number; max: number; step?: number; onChange: (v: number) => void; onCommit?: (v: number) => void; className?: string; disabled?: boolean;
}) {
  return (
    <S.Root className={cn("relative flex h-4 w-full touch-none select-none items-center", className)} value={[value]} min={min} max={max} step={step} disabled={disabled}
      onValueChange={(v) => onChange(v[0])} onValueCommit={(v) => onCommit?.(v[0])}>
      <S.Track className="relative h-1 grow rounded-full bg-hover"><S.Range className="absolute h-full rounded-full bg-accent" /></S.Track>
      <S.Thumb className="block size-3.5 rounded-full border-2 border-accent bg-fg shadow focus:outline-none focus-visible:ring-2 focus-visible:ring-accent/50" aria-label="value" />
    </S.Root>
  );
}

export function Switch({ checked, onChange, disabled }: { checked: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  return (
    <Sw.Root checked={checked} onCheckedChange={onChange} disabled={disabled} className="relative h-5 w-9 rounded-full bg-hover transition-colors data-[state=checked]:bg-accent disabled:opacity-40">
      <Sw.Thumb className="block size-4 translate-x-0.5 rounded-full bg-white shadow transition-transform data-[state=checked]:translate-x-[18px]" />
    </Sw.Root>
  );
}

export interface Option<T extends string> { value: T; label: string; disabled?: boolean; hint?: string }

export function Select<T extends string>({ value, options, onChange, className, disabled }: { value: T; options: Option<T>[]; onChange: (v: T) => void; className?: string; disabled?: boolean }) {
  return (
    <Sel.Root value={value} onValueChange={(v) => onChange(v as T)} disabled={disabled}>
      <Sel.Trigger className={cn("inline-flex h-8 w-full items-center justify-between gap-2 rounded-md border border-border bg-bg px-2.5 text-[13px] text-fg hover:border-border-strong focus:border-accent focus:outline-none disabled:opacity-50", className)}>
        <Sel.Value />
        <Sel.Icon><ChevronDown className="size-3.5 text-muted" /></Sel.Icon>
      </Sel.Trigger>
      <Sel.Portal>
        <Sel.Content position="popper" sideOffset={4} className="z-[60] min-w-[var(--radix-select-trigger-width)] overflow-hidden rounded-md border border-border-strong bg-raised p-1 shadow-2xl">
          <Sel.Viewport>
            {options.map((o) => (
              <Sel.Item key={o.value} value={o.value} disabled={o.disabled} className="relative flex cursor-default select-none items-center rounded px-2 py-1.5 pl-7 text-[13px] text-fg outline-none data-[disabled]:opacity-40 data-[highlighted]:bg-accent/20">
                <Sel.ItemIndicator className="absolute left-2"><Check className="size-3.5" /></Sel.ItemIndicator>
                <Sel.ItemText>{o.label}</Sel.ItemText>
                {o.hint && <span className="ml-2 text-[11px] text-faint">{o.hint}</span>}
              </Sel.Item>
            ))}
          </Sel.Viewport>
        </Sel.Content>
      </Sel.Portal>
    </Sel.Root>
  );
}

export function Segmented<T extends string>({ value, options, onChange }: { value: T; options: Option<T>[]; onChange: (v: T) => void }) {
  return (
    <div className="inline-flex flex-wrap rounded-md border border-border bg-bg p-0.5">
      {options.map((o) => (
        <button key={o.value} type="button" disabled={o.disabled} title={o.hint} onClick={() => onChange(o.value)}
          className={cn("rounded px-2.5 py-1 text-xs transition-colors disabled:opacity-40", value === o.value ? "bg-raised text-fg shadow-sm" : "text-muted hover:text-fg")}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function NumberInput({ value, onChange, min, max, step = 1, suffix, className }: { value: number; onChange: (v: number) => void; min?: number; max?: number; step?: number; suffix?: string; className?: string }) {
  return (
    <div className={cn("relative", className)}>
      <Input type="number" value={Number.isFinite(value) ? value : 0} min={min} max={max} step={step} className="pr-8 tabular"
        onChange={(e) => { const v = parseFloat(e.target.value); if (!Number.isNaN(v)) onChange(v); }} />
      {suffix && <span className="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 text-[11px] text-faint">{suffix}</span>}
    </div>
  );
}

export function Badge({ children, tone = "neutral", className }: { children: ReactNode; tone?: "neutral" | "keep" | "review" | "remove" | "accent" | "transition" | "overlay"; className?: string }) {
  const tones = {
    neutral: "bg-hover text-muted",
    keep: "bg-keep/15 text-keep",
    review: "bg-review/15 text-review",
    remove: "bg-remove/15 text-remove",
    accent: "bg-accent/15 text-accent",
    transition: "bg-transition/15 text-transition",
    overlay: "bg-overlay/15 text-overlay",
  };
  return <span className={cn("inline-flex items-center gap-1 rounded px-1.5 py-px text-[10.5px] font-medium", tones[tone], className)}>{children}</span>;
}

export function SectionTitle({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex items-center justify-between px-3 pb-1.5 pt-3">
      <h3 className="text-[11px] font-semibold uppercase tracking-wider text-faint">{children}</h3>
      {action}
    </div>
  );
}
