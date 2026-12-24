import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./design/index.css";
import { App } from "./app/App";
import { appearance } from "./core/appearance";
import { restorePage } from "./core/page";
import { AppearanceProvider } from "./theme-kit/ui/AppearanceProvider";
import { Toasts } from "./theme-kit/ui/Toasts";
import { Tooltips } from "./theme-kit/ui/Tooltips";

restorePage();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <AppearanceProvider appearance={appearance}>
      <App />
      <Toasts />
      <Tooltips />
    </AppearanceProvider>
  </StrictMode>,
);
