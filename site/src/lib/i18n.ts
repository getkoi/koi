import type { FileRoutesByTo } from "../routeTree.gen";
export type Language = "pt" | "en";
export const languages = { pt: "pt-BR", en: "en-US" } as const;
// /releases.json is a server route koi reads, not a page.
type Routes = Exclude<keyof FileRoutesByTo, "/" | "/releases.json">;
// A new page route requires a public pathname in each language.
export const translated = {
  "/$locale": { pt: "/", en: "/en" },
  "/$locale/docs": { pt: "/docs", en: "/en/docs" },
  "/$locale/docs/$": { pt: "/docs/$", en: "/en/docs/$" },
  "/$locale/guides": { pt: "/guias", en: "/en/guides" },
  "/$locale/guides/$": { pt: "/guias/$", en: "/en/guides/$" },
  "/$locale/stories": { pt: "/historias", en: "/en/stories" },
  "/$locale/stories/harvest-engineering": {
    pt: "/historias/engenharia-em-ciclos",
    en: "/en/stories/harvest-engineering",
  },
  "/$locale/stories/koi-paths": {
    pt: "/historias/caminhos-do-koi",
    en: "/en/stories/koi-paths",
  },
  "/$locale/stories/guides-and-sensors": {
    pt: "/historias/guias-e-sensores",
    en: "/en/stories/guides-and-sensors",
  },
  "/$locale/stories/not-a-hammer": {
    pt: "/historias/nem-tudo-e-prego",
    en: "/en/stories/not-a-hammer",
  },
  "/$locale/recipes": { pt: "/receitas", en: "/en/recipes" },
  "/$locale/recipes/sandbox": {
    pt: "/receitas/sandbox",
    en: "/en/recipes/sandbox",
  },
  "/$locale/pricing": { pt: "/preco", en: "/en/pricing" },
} as const satisfies Record<Routes, Record<Language, string>>;
export type Page =
  | "home"
  | "docs"
  | "guides"
  | "stories"
  | "article"
  | "ways"
  | "sensors"
  | "hammer"
  | "recipes"
  | "sandboxRecipes"
  | "pricing";
export const sections = {
  home: "/$locale",
  docs: "/$locale/docs",
  guides: "/$locale/guides",
  stories: "/$locale/stories",
  article: "/$locale/stories/harvest-engineering",
  ways: "/$locale/stories/koi-paths",
  sensors: "/$locale/stories/guides-and-sensors",
  hammer: "/$locale/stories/not-a-hammer",
  recipes: "/$locale/recipes",
  sandboxRecipes: "/$locale/recipes/sandbox",
  pricing: "/$locale/pricing",
} as const satisfies Record<Page, Routes>;
function localized(lang: Language) {
  return Object.fromEntries(
    Object.entries(sections).map(([name, key]) => [
      name,
      translated[key][lang],
    ]),
  ) as Record<Page, string>;
}
// Getting started is the first guide.
const firstRun = (lang: Language) => ({
  ...localized(lang),
  guide: translated["/$locale/guides"][lang] + "/first-run",
});
export const paths = { pt: firstRun("pt"), en: firstRun("en") };
// Topics under guides/ are served from the Guides tab; the rest from the
// documentation.
export const isGuide = (id: string) => id.startsWith("guides/");
export function topicPath(lang: Language, id: string) {
  return isGuide(id)
    ? paths[lang].guides + id.slice("guides".length)
    : paths[lang].docs + "/" + id;
}
export function languageOf(path: string): Language {
  return /^\/en(\/|$)/.test(path) ? "en" : "pt";
}
function match(pattern: string, path: string) {
  if (pattern.endsWith("/$")) {
    const prefix = pattern.slice(0, -1);
    return path.startsWith(prefix) && path.length > prefix.length
      ? path.slice(prefix.length)
      : null;
  }
  return path === pattern ? "" : null;
}
function fill(pattern: string, tail: string) {
  return pattern.endsWith("/$") ? pattern.slice(0, -1) + tail : pattern;
}
export function rewriteInput({ url }: { url: URL }) {
  const path = url.pathname.replace(/\/$/, "") || "/",
    lang = languageOf(path);
  for (const [key, names] of Object.entries(translated)) {
    const tail = match(names[lang], path);
    if (tail !== null) {
      url.pathname = fill(key.replace("$locale", lang), tail);
      return url;
    }
  }
  return url;
}
export function rewriteOutput({ url }: { url: URL }) {
  const path = url.pathname.replace(/\/$/, "") || "/",
    lang = languageOf(path);
  for (const [key, names] of Object.entries(translated)) {
    const tail = match(key.replace("$locale", lang), path);
    if (tail !== null) {
      url.pathname = fill(names[lang], tail);
      break;
    }
  }
  return url;
}
export function translatePath(path: string, to: Language) {
  const from = languageOf(path),
    clean = path.replace(/\/$/, "") || "/";
  for (const names of Object.values(translated)) {
    const tail = match(names[from], clean);
    if (tail !== null) return fill(names[to], tail);
  }
  return paths[to].home;
}
