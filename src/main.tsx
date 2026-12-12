import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { isMac } from "@/lib/shortcuts";
import "./index.css";

if (isMac) document.documentElement.classList.add("mac");

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
