import type { APIRoute } from "astro";
import { getCollection } from "astro:content";
import { DOC_SECTIONS, docHref, docsBySection } from "../docs/registry";
import { GH_REPO, SITE_ORIGIN } from "../lib/site";

export const prerender = true;

export const GET: APIRoute = async () => {
  const all = await getCollection("docs");

  const linkLine = (title: string, path: string, note: string) =>
    `- [${title}](${SITE_ORIGIN}${path}): ${note}`;

  const lines = [
    "# koi",
    "",
    "> Framework for driving long, multi-session engineering projects across disposable context windows. Skills: junji (method) + yokai (sensors helper). Driver: yokai. Harnesses: tengu + amabie. Verification bar: atomic .koi/sensors/*.sh — the gate is their aggregate.",
    "",
    "Prefer this index, then fetch linked pages (or use `/llms-full.txt` for a single concatenated dump of the documentation).",
    "",
    "## Site surfaces",
    "",
    linkLine(
      "koi product homepage",
      "/",
      "Framework overview — how junji, yokai, and tengu compose.",
    ),
    linkLine(
      "junji method landing",
      "/junji",
      "The Sentinel landing — method verbs, install, and mental model.",
    ),
    linkLine(
      "yokai brand page",
      "/yokai",
      "Thin driver that verifies phases on disk.",
    ),
    linkLine(
      "Interactive tengu guide",
      "/tengu",
      "Self-correction harness walkthrough (interactive, not plain prose).",
    ),
    "",
    ...DOC_SECTIONS.flatMap((section) => {
      const entries = docsBySection(all, section.id);
      if (!entries.length) return [];
      return [
        `## ${section.label}`,
        "",
        ...entries.map((entry) =>
          linkLine(entry.data.title, docHref(entry.id), entry.data.description),
        ),
        "",
      ];
    }),
    "## Optional",
    "",
    `- [Full docs dump](${SITE_ORIGIN}/llms-full.txt): Concatenated documentation bodies for offline / single-fetch context.`,
    `- [GitHub repository](${GH_REPO}): Source, skills, crates, and ADRs.`,
    "",
  ];

  return new Response(lines.join("\n"), {
    headers: {
      "Content-Type": "text/plain; charset=utf-8",
    },
  });
};
