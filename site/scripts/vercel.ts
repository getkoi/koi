// Writes vercel.json: Vercel serves the prerendered pages in dist/client as
// static files, so the redirects that scripts/serve.ts runs through
// legacyTarget() must be listed here. `bun scripts/vercel.ts` regenerates it;
// scripts/vercel.test.ts fails when the file is stale.
import { mergedTopics, sandboxSections } from "../src/lib/legacy";

export const mediaCache =
  "public, max-age=86400, stale-while-revalidate=604800";
// The same files the media headers below match; scripts/serve.ts uses it.
export const isMedia = (pathname: string) =>
  /^\/(art|blog|authors|brands|fonts|media|junji-cards)\/|\.(svg|png|webp)$/.test(
    pathname,
  );

type Redirect = { source: string; destination: string; permanent: true };

export function vercelConfig() {
  const r: Redirect[] = [];
  const add = (source: string, destination: string) =>
    r.push({ source, destination, permanent: true });
  for (const [old, [pt, en]] of sandboxSections) {
    add(`/docs/yokai/sandbox/${old}`, `/docs/yokai/sandbox#${pt}`);
    add(`/en/docs/yokai/sandbox/${old}`, `/en/docs/yokai/sandbox#${en}`);
    add(`/yokai/docs/sandbox/${old}`, `/en/docs/yokai/sandbox#${en}`);
    add(`/read/:lang(pt|en)/yokai/sandbox/${old}.md`, `/read/:lang/yokai/sandbox.md`);
  }
  for (const [old, now] of mergedTopics) {
    add(`/docs/${old}`, `/docs/${now}`);
    add(`/en/docs/${old}`, `/en/docs/${now}`);
    add(`/read/:lang(pt|en)/${old}.md`, `/read/:lang/${now}.md`);
    const [project, ...rest] = old.split("/");
    add(`/${project}/docs${rest.length ? "/" + rest.join("/") : ""}`, `/en/docs/${now}`);
  }
  add("/blog", "/en/stories");
  add("/blog/harvest-engineering", "/en/stories/harvest-engineering");
  add("/yokai/recipes", "/en/recipes");
  add("/junji", "/en/docs/junji");
  add("/yokai", "/en/docs/yokai");
  add("/:project(koi|junji|yokai)/docs", "/en/docs/:project");
  add("/:project(koi|junji|yokai)/docs/:rest*", "/en/docs/:project/:rest*");
  return {
    $schema: "https://openapi.vercel.sh/vercel.json",
    buildCommand: "bun run build",
    outputDirectory: "dist/client",
    redirects: r,
    headers: [
      {
        source: "/assets/(.*)",
        headers: [{ key: "Cache-Control", value: "public, max-age=31536000, immutable" }],
      },
      // Art, photos, fonts and clips keep their names when they change, so
      // they are not immutable; a day of freshness spares the revalidation
      // round trip on every page, and a week of stale-while-revalidate keeps
      // returning visits instant while the new file downloads.
      {
        source: "/(art|blog|authors|brands|fonts|media|junji-cards)/(.*)",
        headers: [{ key: "Cache-Control", value: mediaCache }],
      },
      {
        source: "/(.*)\\.(svg|png|webp)",
        headers: [{ key: "Cache-Control", value: mediaCache }],
      },
    ],
  };
}

if (import.meta.main)
  await Bun.write("vercel.json", JSON.stringify(vercelConfig(), null, 2) + "\n");
