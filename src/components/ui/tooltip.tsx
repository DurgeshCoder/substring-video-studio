import * as T from "@radix-ui/react-tooltip";
import type { ReactNode } from "react";
import { kbd, type ShortcutId } from "@/lib/shortcuts";

export const TooltipProvider = T.Provider;

export function Tip({ content, children, side = "bottom", shortcut, k }: { content: ReactNode; children: ReactNode; side?: "top" | "bottom" | "left" | "right"; shortcut?: string; k?: ShortcutId }) {
  if (k) shortcut = kbd(k);
  return (
    <T.Root delayDuration={350}>
      <T.Trigger asChild>{children}</T.Trigger>
      <T.Portal>
        <T.Content side={side} sideOffset={6} className="z-50 max-w-72 rounded-md border border-border-strong bg-raised px-2 py-1 text-xs text-fg shadow-xl">
          <span>{content}</span>
          {shortcut && <kbd className="ml-2 rounded bg-hover px-1 py-px font-mono text-[10px] text-muted">{shortcut}</kbd>}
        </T.Content>
      </T.Portal>
    </T.Root>
  );
}
