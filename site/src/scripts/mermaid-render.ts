import { mermaidThemeVariables } from "../dotto/mermaid";
import { isHour, type Hour } from "../dotto/types";

const sources = new WeakMap<HTMLElement, string>();
let initialized = false;
let generation = 0;
let scheduled = 0;

function currentHour(): Hour {
  const theme = document.documentElement.dataset.theme;
  return isHour(theme) ? theme : "yoru";
}

function token(style: CSSStyleDeclaration, name: string, fallback: string) {
  return style.getPropertyValue(name).trim() || fallback;
}

async function renderMermaid() {
  const frames = Array.from(
    document.querySelectorAll<HTMLElement>("[data-mermaid-frame]"),
  );
  if (!frames.length) return;

  const run = ++generation;
  const { default: mermaid } = await import("mermaid");
  if (run !== generation) return;

  const hour = currentHour();
  const rootStyle = getComputedStyle(document.documentElement);
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    suppressErrorRendering: true,
    deterministicIds: true,
    deterministicIDSeed: "koi-docs",
    theme: "base",
    fontFamily: token(rootStyle, "--font-mono", "ui-monospace, monospace"),
    themeVariables: mermaidThemeVariables(hour),
    flowchart: {
      curve: "stepAfter",
      htmlLabels: false,
    },
  });

  for (const frame of frames) {
    const original =
      sources.get(frame) ??
      frame.querySelector<HTMLElement>("[data-mermaid-source]")?.textContent ??
      "";
    if (!original) continue;
    sources.set(frame, original);

    const diagram = document.createElement("div");
    diagram.className = "mermaid";
    diagram.textContent = original;
    frame.replaceChildren(diagram);
    frame.dataset.mermaidState = "rendering";

    try {
      await mermaid.run({ nodes: [diagram], suppressErrors: true });
      if (run !== generation) return;
      frame.dataset.mermaidState = "ready";
    } catch {
      const message = document.createElement("p");
      message.setAttribute("data-slot", "mermaid-error");
      message.textContent = "This diagram could not be rendered. Its Mermaid source follows.";
      const source = document.createElement("pre");
      const code = document.createElement("code");
      code.textContent = original;
      source.append(code);
      frame.replaceChildren(message, source);
      frame.dataset.mermaidState = "error";
    }
  }
}

function scheduleRender() {
  cancelAnimationFrame(scheduled);
  scheduled = requestAnimationFrame(() => void renderMermaid());
}

export function initMermaidLifecycle() {
  if (initialized) return;
  initialized = true;
  document.addEventListener("koi:page-ready", scheduleRender);
  document.addEventListener("koi:theme-change", scheduleRender);
  document.addEventListener("koi:before-swap", () => {
    generation++;
    cancelAnimationFrame(scheduled);
  });
  scheduleRender();
}
