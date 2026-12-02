import type { Language } from "./i18n";

// Usage recordings in public/media/, made from examples/videos/*.tape by scripts/record-videos.sh.
// Both languages share the files (commands and output are English); captions and descriptions
// are translated. Embed one with <Clip name="…" /> on its own line in Markdown, or the Clip
// component in a page. See DESIGN.md › Media.
export const clips = {
  "home-plan": {
    caption: { en: "The plan, on disk", pt: "O plano, no disco" },
    description: {
      en: "A terminal in the demo repository. ls .koi/run lists BOARD.json, CONTEXT.md, METHOD.md, NOTES.md and PLAN.md. koi board status shows three phases, all todo: fetch the orders in the date range, generate the CSV, connect the export to the orders page. CONTEXT.md names the verification bar: npm test exits 0.",
      pt: "Um terminal no repositório de exemplo. ls .koi/run lista BOARD.json, CONTEXT.md, METHOD.md, NOTES.md e PLAN.md. koi board status mostra três fases, todas a fazer: buscar os pedidos do período, gerar o CSV e ligar a exportação à página de pedidos. O CONTEXT.md define a verificação: npm test termina com 0.",
    },
  },
  "home-build": {
    caption: {
      en: "One phase on the board, typed by hand",
      pt: "Uma fase no quadro, digitada à mão",
    },
    description: {
      en: "The board steps /junji next takes around a phase, typed by hand with no agent: koi board move takes P0 from todo to planning and building, the check script runs the tests and both pass, then koi board move takes P0 to sealing and, with an outcome, to done. koi board status then selects P1, Generate the CSV.",
      pt: "Os passos de quadro que o /junji next dá em uma fase, digitados à mão, sem agente: koi board move leva a P0 de a fazer para planejamento e construção, o script de verificação roda os testes e os dois passam, e koi board move leva a P0 para selagem e, com um resultado, para concluída. Depois, koi board status seleciona a P1, Gerar o CSV.",
    },
  },
  "yokai-setup": {
    caption: {
      en: "yokai setup, up to Start run",
      pt: "yokai setup até o Start run",
    },
    description: {
      en: "yokai setup in the demo repository. It asks how to choose models (one model), confirms Claude Code on the host, shows the check script, runs the tests when it is approved, lists the three phases at the medium tier and ends at Review and start. Start run opens the cockpit on phase P0 at the Plan step, waiting on the agent. The recording stops there, before the agent's first turn.",
      pt: "yokai setup no repositório de exemplo. Ele pergunta como escolher modelos (um modelo), confirma o Claude Code no host, mostra o script de verificação, roda os testes depois da aprovação, lista as três fases no nível médio e termina em Revisar e iniciar. Start run abre o cockpit na fase P0, na etapa Plan, esperando o agente. A gravação para aí, antes do primeiro turno do agente.",
    },
  },
  "getting-started": {
    caption: {
      en: "Install koi, then koi setup and koi doctor",
      pt: "Instalar o koi e rodar koi setup e koi doctor",
    },
    description: {
      en: "A fresh terminal. The koi installer downloads koi. koi setup --yes installs the junji skill and the yokai helper skill for each detected agent (Claude Code, Codex, Cursor and OpenCode) and installs yokai. koi doctor then lists every version with a check mark.",
      pt: "Um terminal novo. O instalador baixa o koi. koi setup --yes instala a skill junji e a skill auxiliar do yokai para cada agente encontrado (Claude Code, Codex, Cursor e OpenCode) e instala o yokai. Em seguida, koi doctor lista cada versão com uma marca de verificação.",
    },
  },
} as const satisfies Record<
  string,
  { caption: Record<Language, string>; description: Record<Language, string> }
>;

export type ClipName = keyof typeof clips;
export const clipSize = { width: 1280, height: 800 };
export const isClip = (name: string): name is ClipName =>
  Object.hasOwn(clips, name);

const labels = {
  en: { play: "Play", pause: "Pause", video: "Video" },
  pt: { play: "Reproduzir", pause: "Pausar", video: "Vídeo" },
};
export const toggleIcons = { play: "m7 4 12 8-12 8z", pause: "M8 5v14M16 5v14" };
const escape = (s: string) =>
  s.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");

// Static markup, the same in prerendered Markdown and in the Clip component. ui/clip.ts adds the
// behaviour; without JavaScript the poster stays and the button stays hidden.
export function clipHtml(name: ClipName, lang: Language) {
  const clip = clips[name],
    l = labels[lang],
    id = "clip-" + name + "-desc",
    src = "/media/" + name;
  return (
    `<figure class="clip" data-clip="${name}" data-play="${l.play}" data-pause="${l.pause}">` +
    `<figcaption><span>${escape(clip.caption[lang])}</span>` +
    `<button type="button" class="clip-toggle" hidden aria-label="${l.play}: ${escape(clip.caption[lang])}">` +
    `<svg aria-hidden="true" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="${toggleIcons.play}"/></svg>` +
    `<span>${l.play}</span></button></figcaption>` +
    `<div class="clip-frame">` +
    `<video muted playsinline loop preload="none" disablepictureinpicture width="${clipSize.width}" height="${clipSize.height}" poster="${src}.webp" aria-label="${l.video}: ${escape(clip.caption[lang])}" aria-describedby="${id}">` +
    `<source src="${src}.webm" type="video/webm"><source src="${src}.mp4" type="video/mp4"></video>` +
    `</div><p class="sr-only" id="${id}">${escape(clip.description[lang])}</p></figure>`
  );
}

// What the Markdown feeds (/read/*.md, llms-full) say instead of the player.
export function clipText(name: ClipName, lang: Language) {
  const clip = clips[name];
  return `_${labels[lang].video}: ${clip.caption[lang]}._ ${clip.description[lang]}`;
}

const tag = /^<Clip name="([a-z0-9-]+)" \/>$/gm;
export const clipNames = (source: string) =>
  [...source.matchAll(tag)].map((m) => m[1]);
export const withClips = (
  source: string,
  lang: Language,
  as: "html" | "text" = "html",
) =>
  source.replace(tag, (line, name: string) => {
    if (!isClip(name)) throw new Error(`Unknown clip ${name} in ${line}`);
    return as === "html" ? clipHtml(name, lang) : clipText(name, lang);
  });
