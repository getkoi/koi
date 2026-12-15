import fs from "node:fs";
import path from "node:path";
import matter from "gray-matter";
import { Marked } from "marked";
import Slugger from "github-slugger";
import {
  origin,
  sponsors,
  paths,
  prompt,
  intro,
  repo,
  storyTitle,
  waysTitle,
  hammerTitle,
  sensorsTitle,
  words,
  type Language,
} from "../src/lib/site.ts";
import { descriptions } from "../src/lib/page-head.ts";
import {
  docKinds,
  type Catalog,
  type DocKind,
  type DocumentBody,
  type RecipeCard,
} from "../src/lib/catalog.ts";
import { RECIPES } from "../src/data/recipes.ts";
import { localRecipe } from "./recipes-pt.ts";
import { verbs } from "../src/lib/verbs.ts";
import { overviewTopic } from "../src/lib/handbook.ts";
import { isGuide, topicPath } from "../src/lib/i18n.ts";
import { clipNames, withClips } from "../src/lib/clips.ts";
import {
  installGuide,
  installGuideUrl,
  startGuide,
  startGuideUrl,
  withInstallPrompt,
} from "../src/lib/install.ts";
import {
  cardSrc,
  cardSrcSet,
  placeholderAttr,
  sizes,
  storySrcSet,
} from "../src/lib/images.ts";

const langs = ["pt", "en"] as const;
function write(name: string, data: string) {
  fs.mkdirSync(path.dirname(name), { recursive: true });
  if (!fs.existsSync(name) || fs.readFileSync(name, "utf8") !== data)
    fs.writeFileSync(name, data);
}
const read = (name: string) => fs.readFileSync(name, "utf8");
const json = (name: string, data: unknown) =>
  write("src/generated/" + name + ".json", JSON.stringify(data));
const plain = (s: string) => s.replace(/<[^>]*>/g, "").replace(/[`*_]/g, "");
// <StarterPrompt /> on its own line becomes the first-run prompt, so the handbook and the
// landing page share one text.
const withPrompt = (source: string, l: Language) =>
  source.replace(/^<StarterPrompt \/>$/gm, () => "```text\n" + prompt[l] + "\n```");
// The embeds a docs page may carry: recordings and the prompts.
const withEmbeds = (source: string, l: Language, as: "html" | "text" = "html") =>
  withInstallPrompt(withClips(source, l, as), l, as);
function normalize(body: string) {
  return body
    .replace(/\]\(\/(koi|junji|yokai)\/docs(?=[/#)])/g, "](/en/docs/$1")
    .replace(/\]\(\/yokai\/recipes/g, "](/en/recipes");
}
function render(source: string): DocumentBody {
  const slugger = new Slugger(),
    headings: DocumentBody["headings"] = [];
  const md = new Marked({
    renderer: {
      heading({ tokens, depth }) {
        const html = this.parser.parseInline(tokens),
          text = plain(html),
          id = slugger.slug(text);
        if (depth === 2) headings.push({ text, id });
        return "<h" + depth + ' id="' + id + '">' + html + "</h" + depth + ">";
      },
      code(token) {
        if (token.lang !== "mermaid") return false;
        const title = token.text.match(/accTitle: (.+)/)?.[1],
          description = token.text.match(/accDescr: (.+)/)?.[1];
        if (!title || !description) return false;
        return (
          '<figure class="flow-note"><strong>' +
          title +
          "</strong><p>" +
          description +
          "</p></figure>"
        );
      },
      image({ href, text }) {
        const card = href.match(/^\/art\/verbs\/([a-z]+)-card\.webp$/)?.[1];
        if (card)
          return `<img class="related-print" alt="" width="40" height="56" loading="lazy" decoding="async" src="${cardSrc(card)}" srcset="${cardSrcSet(card)}" sizes="${sizes.print}"${placeholderAttr(href)}/>`;
        const story = /^\/blog\/[a-z-]+\/\d\d-[a-z-]+\.webp$/.test(href);
        return (
          '<img loading="lazy" decoding="async" width="768" height="512" src="' +
          href +
          '"' +
          (story
            ? ` srcset="${storySrcSet(href)}" sizes="${sizes.story}"`
            : "") +
          placeholderAttr(href) +
          ' alt="' +
          text.replaceAll('"', "&quot;") +
          '"/>'
        );
      },
    },
  });
  const html = md
    .parse(source, { async: false })
    .replaceAll("<table>", '<div class="table-scroll" tabindex="0"><table>')
    .replaceAll("</table>", "</table></div>");
  return { html, headings };
}
// The search index: one entry per h2 section, so a result can land on the
// section that matched. `headings` are the ids render() gave the same h2s.
// `g` is the part of the site, shown beside each result.
export type SearchEntry = {
  u: string;
  g: string;
  t: string;
  h: string;
  x: string;
};
const searchText = (source: string) =>
  source
    .replace(/<figure[\s\S]*?<\/figure>/g, " ")
    .replace(/<[^>]+>/g, " ")
    .replace(/!\[[^\]]*\]\([^)]*\)/g, " ")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/^```.*$/gm, " ")
    .replace(/^\|[\s|:-]+\|$/gm, " ")
    .replace(/[|*`]|^#+ /gm, " ")
    .replace(/\s+/g, " ")
    .trim();
export function searchEntries(
  g: string,
  url: string,
  title: string,
  source: string,
  headings: DocumentBody["headings"],
): SearchEntry[] {
  // A "## " line inside a code fence is a comment, not a heading.
  const parts = [""];
  let fenced = false;
  for (const line of source.split("\n")) {
    if (line.startsWith("```")) fenced = !fenced;
    if (!fenced && line.startsWith("## ")) parts.push("");
    else parts[parts.length - 1] += line + "\n";
  }
  if (parts.length !== headings.length + 1)
    throw new Error("search index: headings do not match in " + url);
  return parts.flatMap((part, i) => {
    const x = searchText(part);
    if (!i) return x ? [{ u: url, g, t: title, h: "", x }] : [];
    const { id, text } = headings[i - 1];
    return [{ u: url + "#" + id, g, t: title, h: text, x }];
  });
}
// Diagrams follow DESIGN.md: one figure per language, with an accessible SVG and no blank lines.
export function checkDiagrams(id: string, en: string, pt: string) {
  const figures = (source: string) =>
    [...source.matchAll(/<figure class="diagram"[\s\S]*?<\/figure>/g)].map(
      (m) => m[0],
    );
  const pairs = { en: figures(en), pt: figures(pt) };
  if (pairs.en.length !== pairs.pt.length)
    throw new Error(
      `${id}: ${pairs.en.length} English diagrams, ${pairs.pt.length} Portuguese`,
    );
  for (const [lang, list] of Object.entries(pairs))
    for (const figure of list) {
      const problem = /\n\s*\n/.test(figure)
        ? "has a blank line"
        : !/<figcaption[^>]*>/.test(figure)
          ? "has no figcaption"
          : !/<svg[^>]*role="img"[^>]*aria-labelledby="[^"]+"/.test(figure)
            ? 'needs <svg role="img" aria-labelledby>'
            : !/<title id="[^"]+">[^<]+<\/title>/.test(figure)
              ? "has no <title>"
              : !/<desc id="[^"]+">[^<]+<\/desc>/.test(figure)
                ? "has no <desc>"
                : "";
      if (problem) throw new Error(`${id} (${lang}): a diagram ${problem}`);
    }
}
// Clips follow DESIGN.md › Media: the same recordings, in the same order, in both languages.
export function checkClips(id: string, en: string, pt: string) {
  const [a, b] = [clipNames(en), clipNames(pt)];
  if (a.join() !== b.join())
    throw new Error(`${id}: clips ${a.join(", ")} in English, ${b.join(", ")} in Portuguese`);
  for (const name of a) withClips(`<Clip name="${name}" />`, "en");
}
export function generateContent() {
  const search: Record<Language, SearchEntry[]> = { pt: [], en: [] };
  const catalog: Catalog = { pt: [], en: [] },
    full: Record<Language, string[]> = { pt: [], en: [] },
    urls = new Set<string>();
  const root = "src/content/docs";
  const docKind = (id: string, kind: unknown) => {
    if (!docKinds.some((k) => k === kind))
      throw new Error(id + ": frontmatter kind must be one of " + docKinds.join(", "));
    return kind as DocKind;
  };
  const files = (fs.readdirSync(root, { recursive: true }) as string[])
    .filter((name) => name.endsWith(".mdx"))
    .sort();
  for (const name of files) {
    const id = name.replace(/\.mdx$/, "").replace(/\/index$/, "");
    const en = matter(read(path.join(root, name)));
    const pt = read("src/content/pt/docs/" + id + ".md")
      .trim()
      .split("\n\n");
    checkDiagrams(id, en.content, pt.join("\n\n"));
    checkClips(id, en.content, pt.join("\n\n"));
    for (const l of langs) {
      const body = withPrompt(
        l === "pt" ? pt.slice(1).join("\n\n") : normalize(en.content.trim()),
        l,
      );
      const title = l === "pt" ? pt[0].slice(2) : String(en.data.title);
      const description =
        l === "pt" ? plain(pt[1]) : String(en.data.description);
      const url = topicPath(l, id);
      catalog[l].push({
        id,
        title,
        description,
        group: id.split("/")[0],
        order: Number(en.data.order),
        kind: docKind(id, en.data.kind),
      });
      const verbGuide = id === "junji";
      const headerLead = id === "yokai" || id.split("/")[0] === "junji";
      const article =
        headerLead && l === "pt"
          ? withPrompt(pt.slice(2).join("\n\n"), l)
          : body;
      const rendered = render(withEmbeds(article, l));
      json("docs/" + l + "/" + id, rendered);
      search[l].push(
        ...searchEntries(
          isGuide(id) ? words[l].guides : words[l].docs,
          id === overviewTopic ? paths[l].docs : url,
          title,
          withEmbeds(body, l, "text"),
          rendered.headings,
        ),
      );
      const markdown =
        "# " +
        title +
        "\n\n" +
        (l === "en" && id !== overviewTopic ? description + "\n\n" : "") +
        withEmbeds(body, l, "text") +
        (verbGuide
          ? "\n\n" +
            Object.entries(verbs)
              .map(
                ([verb, label]) =>
                  `- [${verb} · ${label[l]}](${paths[l].docs}/junji/${verb})`,
              )
              .join("\n")
          : "") +
        "\n";
      write("public/read/" + l + "/" + id + ".md", markdown);
      full[l].push(markdown);
      if (id !== overviewTopic) urls.add(url);
    }
  }
  const storyHtml: Record<string, string> = {};
  const waysHtml: Record<string, string> = {};
  const sensorsHtml: Record<string, string> = {};
  const hammerHtml: Record<string, string> = {};
  for (const l of langs) {
    const p = paths[l],
      starter =
        "# " +
        (l === "pt" ? "Primeiros passos" : "Getting started") +
        "\n\n" +
        intro[l] +
        "\n\n[" +
        (l === "pt" ? "Instalação" : "Install") +
        "](" +
        origin +
        "/read/" +
        l +
        "/koi/install.md)\n\n" +
        prompt[l] +
        "\n\n" +
        (l === "pt"
          ? "Se a primeira fase ficou como você esperava, envie `/junji goal` no mesmo chat. As outras fases rodam sozinhas, uma por vez, e o agente para e mostra o motivo quando precisa de você: uma verificação falhou, uma fase pede aprovação ou a entrega está pronta para você testar."
          : "If the first phase looks right, send `/junji goal` in the same chat. The remaining phases run on their own, one at a time, and the agent stops and shows why when it needs you: a check failed, a phase is gated, or the delivery is ready for you to try.") +
        "\n\n[" +
        (l === "pt" ? "Execução autônoma" : "Run on its own") +
        "](" +
        origin +
        p.docs +
        "/koi/autonomous)";
    write("public/read/" + l + "/start.md", starter + "\n");
    catalog[l].sort(
      (a, b) =>
        a.group.localeCompare(b.group) ||
        a.order - b.order ||
        a.id.localeCompare(b.id),
    );
    Object.values(p).forEach((url) => urls.add(url));
    const story =
      l === "pt"
        ? read("src/content/pt/harvest.md")
        : normalize(
            matter(read("src/content/blog/harvest-engineering.mdx")).content,
          );
    const ways =
        l === "pt"
          ? read("src/content/pt/koi-paths.md")
          : matter(read("src/content/blog/koi-paths.mdx")).content,
      sensors =
        l === "pt"
          ? read("src/content/pt/guides-and-sensors.md")
          : matter(read("src/content/blog/guides-and-sensors.mdx")).content;
    // Each story is rendered once, for its page and for the search index.
    const told = (url: string, title: string, source: string) => {
      const rendered = render(withClips(source, l));
      search[l].push(
        ...searchEntries(
          words[l].stories,
          url,
          title,
          withClips(source, l, "text"),
          rendered.headings,
        ),
      );
      return rendered.html;
    };
    storyHtml[l] = told(p.article, storyTitle, story);
    waysHtml[l] = told(p.ways, waysTitle[l], ways);
    sensorsHtml[l] = told(p.sensors, sensorsTitle[l], sensors);
    hammerHtml[l] = told(
      p.hammer,
      hammerTitle[l],
      l === "pt"
        ? read("src/content/pt/not-a-hammer.md")
        : matter(read("src/content/blog/not-a-hammer.mdx")).content,
    );
    for (const page of ["pricing"] as const)
      search[l].push({
        u: p[page],
        g: words[l][page],
        t: words[l][page],
        h: "",
        x: descriptions[l][page],
      });
    const recipes: RecipeCard[] = RECIPES.map((r) => ({
      id: r.id,
      kind: r.kind,
      stack: r.stack,
      target: r.target,
      steps: r.steps.map((s) => s.command),
      files: r.files.map((f) => ({
        label: f.label,
        text: read("src/data/" + r.kind + "-recipes/" + f.path).trimEnd(),
      })),
      ...(l === "pt"
        ? localRecipe(r)
        : {
            title: r.title,
            description: r.summary,
            requirements: r.requirements.slice(),
          }),
    }));
    json("recipes-" + l, recipes);
    for (const r of recipes)
      search[l].push({
        u: (r.kind === "sandbox" ? p.sandboxRecipes : p.recipes) + "#" + r.id,
        g: r.kind === "sandbox" ? words[l].sandboxRecipes : words[l].recipes,
        t: r.title,
        h: "",
        x: [r.description, ...r.requirements, ...r.steps].join(" "),
      });
    const system =
      l === "pt"
        ? "Koi reúne ferramentas para agentes de código que compartilham o contexto em arquivos na pasta .koi/ do repositório. Junji é a skill de planejamento e execução. Yokai é o executor opcional de fases preparadas."
        : "Koi is a family of tools for coding agents. Its tools reuse context saved in the repository’s .koi/ folder. Junji is the planning and execution skill. Yokai is an optional driver for prepared phases.";
    const contract =
      l === "pt"
        ? "Instale o koi e rode `koi setup` para instalar a skill Junji (veja Instalação, abaixo). Use begin, plan, refine e next no agente, e goal para as fases rodarem sozinhas. Consulte .koi/run/BOARD.json para a próxima ação. Execute os testes de CONTEXT.md, preserve as aprovações humanas e registre o commit. O executável `koi` instala e atualiza a skill Junji e o Yokai (`koi setup`, `koi update`), confere a instalação (`koi doctor`) e move os cartões do quadro (`koi board status|move`). O Junji precisa dele para os comandos de quadro."
        : "Install koi and run `koi setup` to install the Junji skill (see Install, below). Use /junji begin, /junji plan, /junji refine, then /junji next, or /junji goal to run the phases on their own. Read .koi/run/BOARD.json for the next action and NOTES.md for decisions. Run every check in CONTEXT.md and commit verified work. Human-gated actions require explicit authorization. The `koi` CLI installs and updates the Junji skill and Yokai (`koi setup`, `koi update`), checks the install (`koi doctor`), and moves board cards (`koi board status|move`); Junji needs it for board commands. After all phases pass, ask before consolidation removes .koi/run/.";
    const index = [
      "# Koi",
      "> " + system,
      contract,
      "## " + (l === "pt" ? "Instalação" : "Install"),
      "- [" +
        (l === "pt"
          ? "Guia de instalação para agentes"
          : "Install guide for agents") +
        "](" +
        installGuideUrl +
        "): " +
        (l === "pt"
          ? "os passos, em inglês, que um agente de código segue para instalar o koi, a skill Junji e, se o usuário quiser, o Yokai."
          : "the steps a coding agent follows to install koi, the Junji skill and, if the user wants it, Yokai."),
      "- [" +
        (l === "pt"
          ? "Do zero a um projeto rodando, para agentes"
          : "From nothing to a running project, for agents") +
        "](" +
        startGuideUrl +
        "): " +
        (l === "pt"
          ? "os passos, em inglês, que um agente de código segue numa conversa só: instalar, planejar com o Junji, configurar o Yokai e rodar as fases."
          : "the steps a coding agent follows in one conversation: install, plan with Junji, set up Yokai and run the phases."),
      "## " + (l === "pt" ? "Primeira fase" : "First phase"),
      "- [Prompt](" + origin + "/read/" + l + "/start.md)",
      "- [" +
        (l === "pt"
          ? "Repositório (Junji, Yokai e este site)"
          : "Repository (Junji, Yokai and this site)") +
        "](" +
        repo +
        ")",
      "## " + (l === "pt" ? "Documentação" : "Documentation"),
      ...catalog[l].map(
        (d) =>
          "- [" +
          d.title +
          "](" +
          origin +
          "/read/" +
          l +
          "/" +
          d.id +
          ".md): " +
          d.description,
      ),
      "## " + (l === "pt" ? "Preço" : "Pricing"),
      l === "pt"
        ? "O Koi é de graça para sempre, sem plano pago, sem paywall e sem conta, sob a licença MIT. Sponsors pelo GitHub (" + sponsors + ") são bem-vindos, nunca obrigatórios, e não liberam nada a mais."
        : "Koi is free forever: no paid plan, no paywall, no account, MIT licensed. GitHub sponsorship (" + sponsors + ") is welcome, never required, and unlocks nothing extra.",
      "## Optional",
      "- [Full text](" +
        origin +
        (l === "pt" ? "/llms-full-pt.txt" : "/llms-full.txt") +
        ")",
      "- [Português](" + origin + "/llms-pt.txt)",
      "- [English](" + origin + "/llms.txt)",
    ].join("\n\n");
    write("public/llms" + (l === "pt" ? "-pt" : "") + ".txt", index + "\n");
    write(
      "public/llms-full" + (l === "pt" ? "-pt" : "") + ".txt",
      [index, starter, ...full[l]].join("\n\n---\n\n"),
    );
  }
  for (const t of catalog.en)
    if ((t.kind === "tutorial") !== isGuide(t.id))
      throw new Error(
        t.id + ": tutorials, and only tutorials, live in the guides/ folder",
      );
  write(
    "public/install.md",
    installGuide(read("src/content/docs/koi/install.mdx")),
  );
  write("public/start.md", startGuide());
  json("catalog", catalog);
  for (const l of langs) json("search/" + l, search[l]);
  json("stories", { storyHtml, waysHtml, sensorsHtml, hammerHtml });
  write(
    "public/search.json",
    JSON.stringify(
      catalog.en.map((d) => ({
        ...d,
        navLabel: d.title,
        href: topicPath("en", d.id),
        section: d.group,
        text: plain(read("public/read/en/" + d.id + ".md")),
      })),
    ),
  );
  write(
    "public/sitemap.xml",
    '<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">' +
      [...urls]
        .map((u) => "<url><loc>" + origin + u + "</loc></url>")
        .join("") +
      "</urlset>",
  );
  write(
    "public/robots.txt",
    "User-agent: *\nAllow: /\nSitemap: " + origin + "/sitemap.xml\n",
  );
  return [...urls];
}
if (import.meta.main) generateContent();
