import * as M from "@radix-ui/react-dropdown-menu";
import { Check, ChevronRight } from "lucide-react";
import type { ReactNode } from "react";
import { kbd, type ShortcutId } from "@/lib/shortcuts";
import { cn } from "@/lib/utils";

const content = "z-[60] min-w-56 rounded-lg border border-border-strong bg-panel p-1 text-[13px] text-fg shadow-2xl";
const item = "relative flex h-7 cursor-default select-none items-center gap-2 rounded-md px-2 outline-none data-[disabled]:opacity-40 data-[highlighted]:bg-accent data-[highlighted]:text-white [&_svg]:size-3.5 [&_svg]:shrink-0";

/** A menu-bar style dropdown: a quiet text button that opens a list of commands. */
export function Menu({ label, children }: { label: ReactNode; children: ReactNode }) {
  return (
    <M.Root modal={false}>
      <M.Trigger className="h-7 rounded-md px-2.5 text-[12.5px] text-muted outline-none transition-colors hover:bg-hover hover:text-fg data-[state=open]:bg-hover data-[state=open]:text-fg">
        {label}
      </M.Trigger>
      <M.Portal>
        <M.Content align="start" sideOffset={6} className={content}>{children}</M.Content>
      </M.Portal>
    </M.Root>
  );
}

export function MenuItem({ children, onSelect, k, icon, disabled, checked }: {
  children: ReactNode; onSelect: () => void; k?: ShortcutId; icon?: ReactNode; disabled?: boolean; checked?: boolean;
}) {
  return (
    <M.Item disabled={disabled} onSelect={onSelect} className={item}>
      <span className="grid w-4 place-items-center">{checked ? <Check /> : icon}</span>
      <span className="flex-1">{children}</span>
      {k && <span className="ml-6 font-mono text-[11px] opacity-60">{kbd(k)}</span>}
    </M.Item>
  );
}

export function MenuSub({ label, icon, children }: { label: ReactNode; icon?: ReactNode; children: ReactNode }) {
  return (
    <M.Sub>
      <M.SubTrigger className={cn(item, "data-[state=open]:bg-hover")}>
        <span className="grid w-4 place-items-center">{icon}</span>
        <span className="flex-1">{label}</span>
        <ChevronRight />
      </M.SubTrigger>
      <M.Portal>
        <M.SubContent sideOffset={4} className={content}>{children}</M.SubContent>
      </M.Portal>
    </M.Sub>
  );
}

export const MenuSeparator = () => <M.Separator className="my-1 h-px bg-border" />;
export const MenuLabel = ({ children }: { children: ReactNode }) => (
  <M.Label className="px-2 pb-0.5 pt-1.5 text-[10.5px] font-semibold uppercase tracking-wider text-faint">{children}</M.Label>
);

/** A compact icon button that opens a command list (e.g. "+" on a track header). */
export function IconMenu({ icon, label, children, className }: { icon: ReactNode; label: string; children: ReactNode; className?: string }) {
  return (
    <M.Root modal={false}>
      <M.Trigger aria-label={label} title={label}
        className={cn("grid size-4 shrink-0 place-items-center rounded text-faint outline-none hover:bg-hover hover:text-fg data-[state=open]:bg-hover data-[state=open]:text-fg [&_svg]:size-3", className)}>
        {icon}
      </M.Trigger>
      <M.Portal>
        <M.Content align="start" sideOffset={6} className={content}>{children}</M.Content>
      </M.Portal>
    </M.Root>
  );
}
