import type { APIRoute } from "astro";
import { getCollection } from "astro:content";
import { docHref, sectionLabel, sortDocs } from "../../docs/registry";

export const prerender = true;

function searchableText(body: string): string {
  return body
    .replace(/^---[\s\S]*?---/m, " ")
    .replace(/```[\s\S]*?```/g, " ")
    .replace(/<[^>]+>/g, " ")
    .replace(/[[\]_*`>#|()-]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

export const GET: APIRoute = async () => {
  const docs = sortDocs(await getCollection("docs")).map((entry) => ({
    title: entry.data.title,
    navLabel: entry.data.navLabel,
    description: entry.data.description,
    section: sectionLabel(entry.data.section),
    href: docHref(entry.id),
    text: searchableText(entry.body ?? "").slice(0, 6000),
  }));

  return new Response(JSON.stringify(docs), {
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "public, max-age=3600",
    },
  });
};
