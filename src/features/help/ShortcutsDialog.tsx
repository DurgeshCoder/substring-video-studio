import { useMemo, useState } from "react";
import { Search } from "lucide-react";
import { Dialog } from "@/components/ui/dialog";
import { SHORTCUTS, formatCombo, type ShortcutGroup } from "@/lib/shortcuts";
import { useEditor } from "@/stores/editor";

const GROUPS: ShortcutGroup[] = ["Playback & navigation", "Timeline editing", "Timeline view", "Panels & tabs", "Project"];

export function Keys({ combo }: { combo: string }) {
  return <kbd className="inline-flex h-5 min-w-5 items-center justify-center rounded border border-border-strong bg-raised px-1.5 font-mono text-[11px] text-fg shadow-[0_1px_0_rgba(0,0,0,.4)]">{formatCombo(combo)}</kbd>;
}

/** Searchable list of every shortcut (Camtasia for Mac layout). */
export function ShortcutList({ query = "" }: { query?: string }) {
  const q = query.trim().toLowerCase();
  const rows = useMemo(() => SHORTCUTS.filter((s) => !q || s.label.toLowerCase().includes(q) || s.keys.some((k) => formatCombo(k).toLowerCase().includes(q))), [q]);
  return (
    <div className="grid grid-cols-2 gap-x-8 gap-y-5">
      {GROUPS.map((g) => {
        const items = rows.filter((s) => s.group === g);
        if (!items.length) return null;
        return (
          <section key={g}>
            <h3 className="mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-faint">{g}</h3>
            <ul className="divide-y divide-border/60">
              {items.map((s) => (
                <li key={s.id} className="flex items-center gap-3 py-1.5 text-xs">
                  <span className="min-w-0 flex-1 text-muted">{s.label}{s.extra && <span className="ml-1.5 rounded bg-accent/15 px-1 text-[9px] font-medium text-accent" title="Not a Camtasia shortcut — extra in this editor">Extra</span>}</span>
                  <span className="flex shrink-0 items-center gap-1">
                    {s.keys.map((k, i) => <span key={k} className="flex items-center gap-1">{i > 0 && <span className="text-[10px] text-faint">or</span>}<Keys combo={k} /></span>)}
                  </span>
                </li>
              ))}
            </ul>
          </section>
        );
      })}
      {rows.length === 0 && <p className="col-span-2 text-xs text-faint">No shortcut matches “{query}”.</p>}
    </div>
  );
}

export function ShortcutsDialog() {
  const open = useEditor((s) => s.shortcutsOpen);
  const setOpen = useEditor((s) => s.setShortcutsOpen);
  const [q, setQ] = useState("");
  return (
    <Dialog open={open} onOpenChange={(o) => { setOpen(o); if (!o) setQ(""); }} title="Keyboard shortcuts" className="w-[860px]"
      description="Same keys as Camtasia for Mac. Items marked Extra are additions for this editor.">
      <div className="relative mb-4">
        <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-faint" />
        <input autoFocus value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search shortcuts…"
          className="h-8 w-full rounded-md border border-border bg-bg pl-8 pr-3 text-xs text-fg outline-none placeholder:text-faint focus:border-accent" />
      </div>
      <ShortcutList query={q} />
    </Dialog>
  );
}
