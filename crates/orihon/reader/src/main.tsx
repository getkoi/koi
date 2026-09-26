import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import "./theme.css";

const root = document.getElementById("root");

if (!root) {
  throw new Error("Orihon reader root is missing");
}

document.documentElement.dataset.theme = "light";

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
