import { readFileSync } from "node:fs";
import path from "node:path";
import { marked, type Tokens } from "marked";
import {
  DOCS,
  GH_BLOB,
  getDoc,
  normalizeRepoPath,
  pathToSlug,
  resolveRepoRelative,
  type DocEntry,
  type DocSlug,
} from "../docs/registry";

/** Repo root: astro build/dev runs with cwd = site/. */
function repoRoot(): string {
  return path.resolve(process.cwd(), "..");
}

export interface TocItem {
  id: string;
  text: string;
  level: 2 | 3;
}

export interface LoadedDoc {
  entry: DocEntry;
  html: string;
  toc: TocItem[];
}

function slugify(text: string): string {
  return text
    .toLowerCase()
    .replace(/<[^>]+>/g, "")
    .replace(/&[a-z]+;/gi, "")
    .replace(/[^\w\s-]/g, "")
    .trim()
    .replace(/\s+/g, "-")
    .replace(/-+/g, "-");
}

function rewriteHref(sourceRepoPath: string, href: string): string {
  const resolved = resolveRepoRelative(sourceRepoPath, href);
  if (resolved === null) return href;

  const hashIdx = resolved.indexOf("#");
  const pathOnly = hashIdx >= 0 ? resolved.slice(0, hashIdx) : resolved;
  const hash = hashIdx >= 0 ? resolved.slice(hashIdx) : "";

  const slugMap = pathToSlug();
  const slug = slugMap.get(normalizeRepoPath(pathOnly));
  if (slug) {
    return `/docs/${slug}${hash}`;
  }

  // Relative path into the repo → GitHub blob
  return `${GH_BLOB}/${normalizeRepoPath(pathOnly)}${hash}`;
}

function extractText(tokens: Tokens.Generic[] | undefined): string {
  if (!tokens) return "";
  return tokens
    .map((t) => {
      if ("text" in t && typeof t.text === "string" && !("tokens" in t)) {
        return t.text;
      }
      if ("tokens" in t && Array.isArray(t.tokens)) {
        return extractText(t.tokens as Tokens.Generic[]);
      }
      if ("text" in t && typeof t.text === "string") return t.text;
      return "";
    })
    .join("");
}

function renderMarkdown(
  sourceRepoPath: string,
  md: string,
): {
  html: string;
  toc: TocItem[];
} {
  const toc: TocItem[] = [];
  const usedIds = new Map<string, number>();

  const renderer = new marked.Renderer();

  renderer.link = ({ href, title, tokens }) => {
    const text = renderer.parser.parseInline(tokens);
    const next = rewriteHref(sourceRepoPath, href ?? "");
    const titleAttr = title ? ` title="${title}"` : "";
    const external =
      next.startsWith("http://") || next.startsWith("https://")
        ? ` target="_blank" rel="noopener"`
        : "";
    return `<a href="${next}"${titleAttr}${external}>${text}</a>`;
  };

  renderer.heading = ({ tokens, depth }) => {
    const text = renderer.parser.parseInline(tokens);
    const plain = extractText(tokens);
    let id = slugify(plain) || `heading-${toc.length}`;
    const n = usedIds.get(id) ?? 0;
    usedIds.set(id, n + 1);
    if (n > 0) id = `${id}-${n}`;

    if (depth === 2 || depth === 3) {
      toc.push({ id, text: plain, level: depth });
    }
    return `<h${depth} id="${id}"><a class="heading-anchor" href="#${id}" aria-hidden="true" tabindex="-1"></a>${text}</h${depth}>`;
  };

  marked.setOptions({
    gfm: true,
    breaks: false,
  });

  const html = marked.parse(md, { renderer }) as string;
  return { html, toc };
}

export function loadDoc(slug: DocSlug | string): LoadedDoc {
  const entry = getDoc(slug);
  if (!entry) {
    throw new Error(`Unknown docs slug: ${slug}`);
  }
  const fsPath = path.join(repoRoot(), entry.repoPath);
  const md = readFileSync(fsPath, "utf8");
  const { html, toc } = renderMarkdown(entry.repoPath, md);
  return { entry, html, toc };
}

export function allDocSlugs(): DocSlug[] {
  return DOCS.map((d) => d.slug);
}
