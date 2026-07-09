/** Docs corpus: slug → source markdown in the repo (single source of truth). */

export type DocSlug = "usage" | "guide" | "anubis";

export interface DocEntry {
  slug: DocSlug;
  title: string;
  navLabel: string;
  description: string;
  /** Path relative to the repo root. */
  repoPath: string;
}

export const GH_BLOB = "https://github.com/matheusps/junji/blob/main";

export const DOCS: readonly DocEntry[] = [
  {
    slug: "usage",
    title: "Using junji",
    navLabel: "Usage",
    description:
      "Install the driver, log the agent in, point it at a junji project, and run.",
    repoPath: "docs/USAGE.md",
  },
  {
    slug: "guide",
    title: "junji — an illustrated guide",
    navLabel: "Guide",
    description:
      "The method, verb by verb: begin, plan, refine, next, consolidate — and the .junji/ working folder.",
    repoPath: "skills/junji/GUIDE.md",
  },
  {
    slug: "anubis",
    title: "anubis — an illustrated guide",
    navLabel: "Anubis",
    description:
      "The self-correction harness: loop implement → check → correct until the tree passes every gate.",
    repoPath: "crates/anubis/GUIDE.md",
  },
] as const;

/** Map normalized repo-relative path → docs slug (for in-corpus link rewrite). */
export function pathToSlug(): Map<string, DocSlug> {
  const map = new Map<string, DocSlug>();
  for (const d of DOCS) {
    map.set(normalizeRepoPath(d.repoPath), d.slug);
  }
  return map;
}

export function getDoc(slug: string): DocEntry | undefined {
  return DOCS.find((d) => d.slug === slug);
}

export function normalizeRepoPath(p: string): string {
  return p.replace(/\\/g, "/").replace(/^\.\//, "").replace(/\/+/g, "/");
}

/**
 * Resolve a relative href from a source markdown file to a repo-root path
 * (no leading slash). Returns null for absolute / hash-only / protocol links.
 */
export function resolveRepoRelative(
  sourceRepoPath: string,
  href: string,
): string | null {
  if (
    !href ||
    href.startsWith("#") ||
    href.startsWith("http://") ||
    href.startsWith("https://") ||
    href.startsWith("mailto:") ||
    href.startsWith("//")
  ) {
    return null;
  }

  const [pathPart, hash = ""] = href.split("#");
  if (!pathPart) return null;

  const sourceDir = sourceRepoPath.includes("/")
    ? sourceRepoPath.slice(0, sourceRepoPath.lastIndexOf("/"))
    : "";

  const joined = sourceDir ? `${sourceDir}/${pathPart}` : pathPart;
  const parts = joined.split("/");
  const stack: string[] = [];
  for (const part of parts) {
    if (part === "" || part === ".") continue;
    if (part === "..") {
      stack.pop();
      continue;
    }
    stack.push(part);
  }
  const resolved = stack.join("/");
  return hash ? `${resolved}#${hash}` : resolved;
}
