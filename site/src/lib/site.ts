import { languages, translatePath, type Language } from "./i18n.ts";
export * from "./i18n.ts";
export const origin = "https://koi.deno.dev";
export const repo = "https://github.com/getkoi/koi";
export const author = "Matheus P. Silva";
export const github = "https://github.com/matheusps";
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
  pt: "Koi reúne ferramentas para trabalhar com agentes de código. Elas guardam o contexto no repositório para você continuar a tarefa em outro chat ou com outro agente.",
  en: "Koi is a family of tools for coding agents. They save context in your repository so you can continue a task in another chat or with another agent.",
};
export const prompt = {
  pt: `Use o Junji neste repositório. Quero resolver [problema]. O resultado que espero é [o que deve mudar].

Confira se há trabalho em andamento em .koi/run/. Se houver, mostre o próximo passo e aguarde. Se for um trabalho novo, prepare o plano e me mostre como testar a primeira fase.

Espere minha aprovação. Depois execute só a primeira fase, rode as verificações combinadas e registre o commit e o que ficou para o próximo chat.`,
  en: `Use Junji in this repository. I want to solve [problem]. The outcome I want is [what should change].

Check .koi/run/ for work in progress. If you find any, show me the next step and wait. For new work, prepare a plan and show me how to test the first phase.

Wait for my approval. Then run only the first phase, run the agreed checks, and record the commit and what the next chat should do.`,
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
