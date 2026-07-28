import type { APIRoute } from "astro";
import { getCollection } from "astro:content";
import { readFile } from "node:fs/promises";
import { resolve, sep } from "node:path";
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

const recipesRoot = resolve("src/data/sensor-recipes");

async function expandRecipes(body: string): Promise<string> {
  const recipePattern = /<RecipeCode\s+path=["']([^"']+)["']\s*\/>/g;
  const matches = [...body.matchAll(recipePattern)];
  let expanded = body;

  for (const match of matches) {
    const relative = match[1];
    const recipePath = resolve(recipesRoot, relative);
    if (!recipePath.startsWith(`${recipesRoot}${sep}`)) {
      throw new Error(`sensor recipe escapes recipe root: ${relative}`);
    }
    const source = (await readFile(recipePath, "utf8")).trimEnd();
    expanded = expanded.replace(match[0], `\`\`\`bash\n${source}\n\`\`\``);
  }

  return expanded.replace(/^import\s+RecipeCode[^\n]*\n+/m, "");
}

export const GET: APIRoute = async () => {
  const all = sortDocs(await getCollection("docs"));

  const parts: string[] = [
    "# koi — full documentation",
    "",
    `> Complete prose dump of ${SITE_ORIGIN}/docs. Index: ${SITE_ORIGIN}/llms.txt`,
    "",
  ];

  for (const entry of all) {
    const body = await expandRecipes(stripFrontmatter(entry.body ?? ""));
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
