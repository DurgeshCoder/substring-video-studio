import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { isMac } from "@/lib/shortcuts";
import { applyStoredAppearance } from "@/lib/appearance";
import "./index.css";

if (isMac) document.documentElement.classList.add("mac");

async function start() {
  // Dev-only browser preview with sample data (see src/dev/preview.ts).
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window) && new URLSearchParams(location.search).has("preview")) {
    (await import("./dev/preview")).installPreview();
  }
  applyStoredAppearance();
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
void start();
