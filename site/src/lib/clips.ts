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
  "koi-setup": {
    caption: {
      en: "koi setup, from the welcome to the summary",
      pt: "koi setup, da abertura ao resumo",
    },
    description: {
      en: "A terminal with koi installed and setup not yet run. koi setup opens with two koi drawn in dots, finds Claude Code and Codex out of five agents and preselects them for the junji skill. The second screen keeps the yokai driver and the yokai helper skill. It then runs six steps, each with a check mark, and ends with koi is ready: the junji skill for Claude Code and Codex, yokai in ~/.cargo/bin, and the next command, /junji begin.",
      pt: "Um terminal com o koi instalado e o setup ainda não executado. O koi setup abre com duas carpas desenhadas em pontos, encontra o Claude Code e o Codex entre cinco agentes e já os marca para a skill junji. A segunda tela mantém o yokai e a skill auxiliar do yokai. Depois ele roda seis etapas, cada uma com uma marca de verificação, e termina com koi is ready: a skill junji para Claude Code e Codex, o yokai em ~/.cargo/bin e o próximo comando, /junji begin.",
    },
  },
  "koi-status": {
    caption: {
      en: "koi with no command: what is installed and what to run next",
      pt: "koi sem comando: o que está instalado e o que rodar em seguida",
    },
    description: {
      en: "A terminal in the demo repository. koi with no command lists the junji skill and the yokai driver as current, one copy of the yokai helper skill as behind koi, no ACP agents, and the repository's board at 0 of 3 phases. Its last lines name the next command: koi setup --sync. That command re-copies the skills, and koi run again shows every row current, with /junji next as the next command.",
      pt: "Um terminal no repositório de exemplo. O koi sem comando lista a skill junji e o yokai como atuais, uma cópia da skill auxiliar do yokai como atrasada em relação ao koi, nenhum agente ACP e o quadro do repositório com 0 de 3 fases. As últimas linhas dizem o próximo comando: koi setup --sync. Esse comando copia as skills de novo, e o koi, rodado outra vez, mostra todas as linhas atuais, com /junji next como próximo comando.",
    },
  },
  "koi-setup-failure": {
    caption: {
      en: "koi setup when a step fails",
      pt: "koi setup quando uma etapa falha",
    },
    description: {
      en: "For this recording the yokai installer address points at a release that does not exist. koi setup finds Claude Code, keeps the defaults and starts installing. The Install yokai step is marked with a cross, the screen says the steps after it did not run, and the reason is printed below: the download returned error 404.",
      pt: "Nesta gravação, o endereço do instalador do yokai aponta para uma release que não existe. O koi setup encontra o Claude Code, mantém os padrões e começa a instalar. A etapa Install yokai fica marcada com um x, a tela diz que as etapas seguintes não rodaram e o motivo aparece abaixo: o download retornou o erro 404.",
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
// The MP4 comes first: H.264 is hardware-decoded everywhere, while Safari
// would otherwise pick the VP9 WebM and may decode it in software. The codec
// strings let a browser skip a source it cannot play without fetching it.
// avc1.640032 is High profile, level 5.0, what scripts/record-videos.sh
// encodes; scripts/clips.test.ts checks it against the files.
export const clipCodecs = {
  mp4: 'video/mp4; codecs="avc1.640032"',
  webm: 'video/webm; codecs="vp9"',
} as const;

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
    `<source src="${src}.mp4" type='${clipCodecs.mp4}'><source src="${src}.webm" type='${clipCodecs.webm}'></video>` +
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
