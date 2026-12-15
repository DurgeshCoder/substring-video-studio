import logoMark from "@/assets/logo-mark.svg";
import { useEffect } from "react";
import { Toaster } from "sonner";
import { TooltipProvider } from "@/components/ui/tooltip";
import { isTauri } from "@/ipc/api";
import { useApp } from "@/stores/app";
import { useBackendEvents } from "@/hooks/useBackendEvents";
import { useShortcuts } from "@/hooks/useShortcuts";
import { ShortcutsDialog } from "@/features/help/ShortcutsDialog";
import { Home } from "@/features/home/Home";
import { Editor } from "@/features/editor/Editor";
import { SettingsScreen } from "@/features/settings/SettingsScreen";
import { JobsDrawer } from "@/features/jobs/JobsDrawer";
import { DragGhost } from "@/features/overlays/DragGhost";
import { useResolvedTheme } from "@/hooks/useResolvedTheme";

export default function App() {
  const route = useApp((s) => s.route);
  const projectId = useApp((s) => s.projectId);
  const theme = useResolvedTheme();
  useBackendEvents();
  useShortcuts();

  useEffect(() => {
    if (!isTauri()) return;
    const s = useApp.getState();
    void s.loadSettings();
    void s.refreshTools();
    void s.loadJobs();
  }, []);

  if (!isTauri()) {
    return (
      <div className="grid h-full place-items-center text-center text-sm text-muted">
        <div>
          <img src={logoMark} alt="" className="mx-auto mb-3 size-16" />
          <div className="mb-2 text-lg font-semibold text-fg">AI Video Studio</div>
          This interface runs inside the desktop app. Start it with <code className="rounded bg-raised px-1.5 py-0.5">npm run tauri dev</code>.
        </div>
      </div>
    );
  }

  return (
    <TooltipProvider delayDuration={350}>
      <div className="flex h-full flex-col">
        {route === "home" && <Home />}
        {route === "editor" && projectId && <Editor projectId={projectId} />}
        {route === "settings" && <SettingsScreen />}
      </div>
      <JobsDrawer />
      <DragGhost />
      <ShortcutsDialog />
      <Toaster theme={theme} position="bottom-right" richColors closeButton toastOptions={{ className: "!bg-raised !border-border-strong" }} />
    </TooltipProvider>
  );
}
