import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import { App } from "./App";
import "./theme.css";

const root = document.getElementById("root");

if (!root) {
  throw new Error("Orihon reader root is missing");
}

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
