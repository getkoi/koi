// Nitro route rules for the site: the old-URL redirects, the cache
// headers and the security headers. vite.config.ts hands them to nitro(), which turns them into
// Vercel's CDN routes on deploy and applies them in `pnpm start` locally.
// Every redirect here must agree with legacyTarget(), which the dev server
// and the client router use; scripts/hosting.test.ts checks that.
import { readdirSync } from "node:fs";
import {
  mergedTopics,
  movedPages,
  sandboxSections,
  topicUrl,
} from "../src/lib/legacy";

export const mediaCache =
  "public, max-age=86400, stale-while-revalidate=604800";
const mediaDirs = [
  "art",
  "blog",
  "authors",
  "brands",
  "fonts",
  "media",
  "junji-cards",
];
// The same files the media rules below match.
export const isMedia = (pathname: string) =>
  new RegExp(`^/(${mediaDirs.join("|")})/|\\.(svg|png|webp)$`).test(pathname);

const languages = ["pt", "en"] as const;
const projects = ["koi", "junji", "yokai"] as const;

// Literal source → destination pairs, plus `/**` prefixes that keep the
// rest of the path.
export function redirects(): [string, string][] {
  const r: [string, string][] = [];
  const add = (source: string, destination: string) =>
    r.push([source, destination]);
  for (const [old, [pt, en]] of sandboxSections) {
    add(`/docs/yokai/sandbox/${old}`, `/docs/yokai/sandbox#${pt}`);
    add(`/en/docs/yokai/sandbox/${old}`, `/en/docs/yokai/sandbox#${en}`);
    add(`/yokai/docs/sandbox/${old}`, `/en/docs/yokai/sandbox#${en}`);
    for (const lang of languages)
      add(`/read/${lang}/yokai/sandbox/${old}.md`, `/read/${lang}/yokai/sandbox.md`);
  }
  for (const [old, now] of mergedTopics) {
    add(`/docs/${old}`, topicUrl("", now));
    add(`/en/docs/${old}`, topicUrl("/en", now));
    for (const lang of languages)
      add(`/read/${lang}/${old}.md`, `/read/${lang}/${now}.md`);
    const [project, ...rest] = old.split("/");
    // Only the three old project sites had a /<project>/docs address.
    if ((projects as readonly string[]).includes(project))
      add(`/${project}/docs${rest.length ? "/" + rest.join("/") : ""}`, topicUrl("/en", now));
  }
  for (const [old, now] of movedPages) add(old, now);
  add("/blog", "/en/stories");
  add("/blog/harvest-engineering", "/en/stories/harvest-engineering");
  add("/yokai/recipes", "/en/recipes");
  add("/junji", "/en/docs/junji");
  add("/yokai", "/en/docs/yokai");
  add("/docs/koi", "/docs");
  add("/en/docs/koi", "/en/docs");
  for (const project of projects) {
    add(`/${project}/docs`, project === "koi" ? "/en/docs" : `/en/docs/${project}`);
    add(`/${project}/docs/**`, `/en/docs/${project}/**`);
  }
  return r;
}

// Sent on every response. The CSP allows only this origin: the pages, the
// koi's worker, the clips and Vercel's analytics scripts are all served from
// here. Inline scripts and styles stay allowed because the prerendered pages
// carry TanStack Start's hydration scripts and React inline styles.
export const securityHeaders: Record<string, string> = {
  "content-security-policy": [
    "default-src 'self'",
    "script-src 'self' 'unsafe-inline'",
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data: blob:",
    "font-src 'self' data:",
    "media-src 'self'",
    "connect-src 'self'",
    "worker-src 'self' blob:",
    "object-src 'none'",
    "base-uri 'self'",
    "form-action 'self'",
    "frame-ancestors 'none'",
    "upgrade-insecure-requests",
  ].join("; "),
  "x-content-type-options": "nosniff",
  "x-frame-options": "DENY",
  "referrer-policy": "strict-origin-when-cross-origin",
  "permissions-policy":
    "camera=(), microphone=(), geolocation=(), payment=(), usb=(), interest-cohort=()",
  "cross-origin-opener-policy": "same-origin",
};

type RouteRule = {
  redirect?: { to: string; status: 308 };
  headers?: Record<string, string>;
};

export function routeRules(publicDir = "public") {
  const rules: Record<string, RouteRule> = {
    "/**": { headers: securityHeaders },
    // Hashed build output never changes under its name.
    "/assets/**": {
      headers: { "cache-control": "public, max-age=31536000, immutable" },
    },
  };
  // Art, photos, fonts and clips keep their names when they change, so they
  // are not immutable; a day of freshness spares the revalidation round
  // trip on every page, and a week of stale-while-revalidate keeps
  // returning visits instant while the new file downloads.
  for (const dir of mediaDirs)
    rules[`/${dir}/**`] = { headers: { "cache-control": mediaCache } };
  for (const file of readdirSync(publicDir))
    if (isMedia("/" + file))
      rules["/" + file] = { headers: { "cache-control": mediaCache } };
  for (const [source, to] of redirects())
    rules[source] = { redirect: { to, status: 308 } };
  return rules;
}
