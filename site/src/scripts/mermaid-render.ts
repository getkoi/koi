const sources = new WeakMap<HTMLElement, string>();
let initialized = false;
let generation = 0;
let scheduled = 0;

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

  const rootStyle = getComputedStyle(document.documentElement);
  const darkMode = document.documentElement.dataset.theme !== "hiru";
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    suppressErrorRendering: true,
    deterministicIds: true,
    deterministicIDSeed: "koi-docs",
    look: "handDrawn",
    handDrawnSeed: 17,
    theme: "base",
    fontFamily: token(rootStyle, "--font-mono", "ui-monospace, monospace"),
    themeVariables: {
      darkMode,
      background: token(rootStyle, "--obsidian", "#16161e"),
      primaryColor: token(rootStyle, "--charcoal", "#24283b"),
      primaryTextColor: token(rootStyle, "--bone", "#c0caf5"),
      primaryBorderColor: token(rootStyle, "--accent", "#cba6f7"),
      secondaryColor: token(rootStyle, "--obsidian", "#16161e"),
      secondaryTextColor: token(rootStyle, "--bone", "#c0caf5"),
      secondaryBorderColor: token(rootStyle, "--steel", "#414868"),
      tertiaryColor: token(rootStyle, "--void", "#1a1b26"),
      tertiaryTextColor: token(rootStyle, "--fog", "#a9b1d6"),
      tertiaryBorderColor: token(rootStyle, "--steel", "#414868"),
      lineColor: token(rootStyle, "--accent", "#cba6f7"),
      textColor: token(rootStyle, "--bone", "#c0caf5"),
      noteBkgColor: token(rootStyle, "--charcoal", "#24283b"),
      noteTextColor: token(rootStyle, "--bone", "#c0caf5"),
      noteBorderColor: token(rootStyle, "--accent", "#cba6f7"),
    },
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
      message.className = "mermaid-error";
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
}
