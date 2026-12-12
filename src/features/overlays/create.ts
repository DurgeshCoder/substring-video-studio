import { open } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import { api, fileSrc } from "@/ipc/api";
import type { Overlay } from "@/ipc/types";
import type { DragPayload } from "@/lib/dnd";
import { imageAspect } from "@/lib/raster";
import { TEXT_TEMPLATES, imageOverlay, textOverlayFromTemplate } from "@/lib/templates";
import { clamp, errorMessage, uid } from "@/lib/utils";
import { useApp } from "@/stores/app";
import { useEditor } from "@/stores/editor";
import { addOverlay, freeTrack } from "./commit";

function frame() {
  const s = useEditor.getState();
  const first = s.snapshot?.timeline.parts[0];
  const a = first ? s.assets.find((x) => x.id === first.assetId) : undefined;
  return { w: a?.info.width || 1920, h: a?.info.height || 1080 };
}

/** Creates an overlay from a library payload at a timeline time, optionally centred at a normalized point. */
export async function createFromPayload(p: DragPayload, startUs: number, opts: { track?: number; center?: { x: number; y: number } } = {}) {
  const s = useEditor.getState();
  const snap = s.snapshot;
  if (!snap || snap.timeline.parts.length === 0) {
    toast.warning("Import the recorded parts first.");
    return;
  }
  const total = snap.layout.totalUs;
  const start = clamp(Math.round(startUs), 0, Math.max(0, total - 500_000));
  let o: Overlay;
  try {
    if (p.kind === "textTemplate") {
      const t = TEXT_TEMPLATES.find((x) => x.id === p.templateId);
      if (!t) return;
      o = textOverlayFromTemplate(t, uid(), start, 0, useApp.getState().settings?.editing.defaultFont);
    } else {
      await api.allowImage(p.path);
      const f = frame();
      o = imageOverlay(uid(), p.path, await imageAspect(fileSrc(p.path)), start, 0, f.w / f.h);
    }
  } catch (e) {
    toast.error(errorMessage(e));
    return;
  }
  o.endUs = Math.min(total, o.endUs);
  if (opts.center) {
    o.x = clamp(opts.center.x - o.w / 2, 0, 1 - o.w);
    o.y = clamp(opts.center.y - o.h / 2, 0, 1 - o.h);
  }
  o.track = opts.track ?? freeTrack(snap.timeline.overlays, o.startUs, o.endUs);
  await addOverlay(o);
}

export async function pickImage(): Promise<string | null> {
  const sel = await open({ multiple: false, title: "Choose an image overlay", filters: [{ name: "Image", extensions: ["png", "jpg", "jpeg", "webp", "svg"] }] });
  return typeof sel === "string" ? sel : null;
}
