import { languages, translatePath, type Language } from "./i18n.ts";
export * from "./i18n.ts";
export const origin = "https://getkoi.vercel.app";
export const repo = "https://github.com/getkoi/koi";
export const author = "Matheus P. Silva";
export const github = "https://github.com/matheusps";
export const sponsors = "https://github.com/sponsors/matheusps";
export const linkedin =
  "https://www.linkedin.com/in/matheus-proc%C3%B3pio-da-silva-898088a6/";
export const words = {
  pt: {
    home: "Início",
    docs: "Documentação",
    guide: "Primeiros passos",
    stories: "Histórias",
    author: "Autor",
    recipes: "Receitas",
    pricing: "Preço",
    menu: "Menu",
    skip: "Pular para o conteúdo",
    copy: "Copiar",
    copied: "Copiado",
    copyFail: "Selecione o texto e copie manualmente.",
    read: "Ler a história",
    language: "Idioma",
  },
  en: {
    home: "Home",
    docs: "Documentation",
    guide: "Getting started",
    stories: "Stories",
    author: "Author",
    recipes: "Recipes",
    pricing: "Pricing",
    menu: "Menu",
    skip: "Skip to content",
    copy: "Copy",
    copied: "Copied",
    copyFail: "Select the text and copy it manually.",
    read: "Read the story",
    language: "Language",
  },
};
export const intro = {
  pt: "Pare de vigiar seus agentes de código. Você combina o plano e como provar que funciona. O Koi executa fase por fase, confere cada resultado no repositório e só para quando a decisão é sua ou quando a entrega está pronta para você testar.",
  en: "Stop babysitting your coding agents. Agree on the plan and how to prove it works. Koi runs it phase by phase, checks every result in your repository, and stops only when the call is yours or the work is ready for you to try.",
};
export const prompt = {
  pt: `Use o Junji neste repositório. Quero resolver [problema]. O resultado que espero é [o que deve mudar].

Confira se há trabalho em andamento em .koi/run/. Se houver, mostre em que ponto está e aguarde. Se for um trabalho novo, prepare um plano em fases, com as verificações que provam que cada fase funciona.

Espere minha aprovação. Depois execute a primeira fase, rode as verificações combinadas e faça o commit. Pare aí para eu conferir o resultado antes de deixar o resto rodar.`,
  en: `Use Junji in this repository. I want to solve [problem]. The outcome I want is [what should change].

Check .koi/run/ for work in progress. If you find any, show me where it stands and wait. For new work, prepare a plan in phases, with the checks that prove each phase works.

Wait for my approval. Then run the first phase, run the agreed checks, and commit. Stop there so I can check the result before the rest runs on its own.`,
};
export function metadata(
  lang: Language,
  path: string,
  title: string,
  description: string,
) {
  const name = title + " · Koi";
  return {
    meta: [
      { title: name },
      { name: "description", content: description },
      { property: "og:title", content: name },
      { property: "og:description", content: description },
      { property: "og:url", content: origin + path },
      { property: "og:image", content: origin + "/art/koi.webp" },
      { property: "og:locale", content: lang === "pt" ? "pt_BR" : "en_US" },
      { name: "twitter:card", content: "summary_large_image" },
    ],
    links: [
      { rel: "canonical", href: origin + path },
      ...(["pt", "en"] as const).map((l) => ({
        rel: "alternate",
        hrefLang: languages[l],
        href: origin + translatePath(path, l),
      })),
    ],
  };
}

export const storyTitle = "Harvest Engineering";
export const waysTitle = { pt: "Os caminhos do Koi", en: "The Paths of Koi" };
