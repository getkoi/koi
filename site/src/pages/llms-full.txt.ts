import type { APIRoute } from "astro";
import { getCollection } from "astro:content";
import { docHref, sectionLabel, sortDocs } from "../docs/registry";
import { SITE_ORIGIN } from "../lib/site";

export const prerender = true;

/** Strip YAML frontmatter from a raw MD/MDX body for the LLM dump. */
function stripFrontmatter(raw: string): string {
  if (!raw.startsWith("---")) return raw;
  const end = raw.indexOf("\n---", 3);
  if (end < 0) return raw;
  return raw.slice(end + 4).replace(/^\n+/, "");
}

export const GET: APIRoute = async () => {
  const all = sortDocs(await getCollection("docs"));

  const parts: string[] = [
    "# koi — full documentation",
    "",
    `> Complete prose dump of ${SITE_ORIGIN}/docs. Index: ${SITE_ORIGIN}/llms.txt. Recipes: ${SITE_ORIGIN}/recipes`,
    "",
  ];

  for (const entry of all) {
    const body = stripFrontmatter(entry.body ?? "");
    parts.push(`# ${sectionLabel(entry.data.section)} / ${entry.data.title}`);
    parts.push("");
    parts.push(`Source: ${SITE_ORIGIN}${docHref(entry.id)}`);
    parts.push("");
    parts.push(body.trimEnd());
    parts.push("");
    parts.push("---");
    parts.push("");
  }

  return new Response(parts.join("\n"), {
    headers: {
      "Content-Type": "text/plain; charset=utf-8",
    },
  });
};
