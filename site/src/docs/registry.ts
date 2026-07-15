/** Docs corpus: slug → source markdown in the repo (single source of truth). */

export type DocSlug =
  | "usage"
  | "guide"
  | "tengu"
  | "tutorials"
  | "mental-model"
  | "cheatsheet"
  | "greenfield-node"
  | "greenfield-rust"
  | "existing-project"
  | "apple-sandbox"
  | "docker-sbx";

export type DocGroup = "primary" | "tutorials";

export interface DocEntry {
  slug: DocSlug;
  title: string;
  navLabel: string;
  description: string;
  /** Path relative to the repo root. */
  repoPath: string;
  group: DocGroup;
}

export const GH_BLOB = "https://github.com/matheusps/mugen/blob/main";

export const DOCS: readonly DocEntry[] = [
  {
    slug: "usage",
    title: "Using mugen",
    navLabel: "Usage",
    description:
      "Install yokai, log the agent in, point it at a junji working folder, and run.",
    repoPath: "docs/USAGE.md",
    group: "primary",
  },
  {
    slug: "guide",
    title: "junji — an illustrated guide",
    navLabel: "Guide",
    description:
      "The method, verb by verb: begin, plan, refine, next, consolidate — and the .mugen/ working folder.",
    repoPath: "skills/junji/GUIDE.md",
    group: "primary",
  },
  {
    slug: "tengu",
    title: "tengu — an illustrated guide",
    navLabel: "Tengu",
    description:
      "The self-correction harness: loop implement → check → correct until the tree passes every gate.",
    repoPath: "crates/tengu/GUIDE.md",
    group: "primary",
  },
  {
    slug: "tutorials",
    title: "Tutorials",
    navLabel: "Hub",
    description:
      "Walkthroughs for project setup and sandboxes — opencode, host-first, then Apple or Docker isolation.",
    repoPath: "docs/tutorials/README.md",
    group: "tutorials",
  },
  {
    slug: "mental-model",
    title: "Sandbox & project home — the map",
    navLabel: "Mental model",
    description:
      "Project home vs run/, who owns the OCI image, Dockerfile vs setup, Apple vs Docker.",
    repoPath: "docs/tutorials/mental-model.md",
    group: "tutorials",
  },
  {
    slug: "cheatsheet",
    title: "Cheatsheet",
    navLabel: "Cheatsheet",
    description: "Copy-paste commands: install, init, build, doctor, yokai, recreate.",
    repoPath: "docs/tutorials/cheatsheet.md",
    group: "tutorials",
  },
  {
    slug: "greenfield-node",
    title: "Greenfield Node (host-first)",
    navLabel: "Greenfield Node",
    description: "New Node repo → mugen init with sandbox off → gate → begin → yokai.",
    repoPath: "docs/tutorials/greenfield-node.md",
    group: "tutorials",
  },
  {
    slug: "greenfield-rust",
    title: "Greenfield Rust (host-first)",
    navLabel: "Greenfield Rust",
    description: "New Rust crate → mugen init with sandbox off → gate → begin → yokai.",
    repoPath: "docs/tutorials/greenfield-rust.md",
    group: "tutorials",
  },
  {
    slug: "existing-project",
    title: "Existing project (host-first)",
    navLabel: "Existing project",
    description: "Adopt mugen on a brownfield repo; wire gate.sh to your real tests.",
    repoPath: "docs/tutorials/existing-project.md",
    group: "tutorials",
  },
  {
    slug: "apple-sandbox",
    title: "Apple Container sandbox",
    navLabel: "Apple sandbox",
    description:
      "backend: apple — container build, in-VM auth, recreate after image changes.",
    repoPath: "docs/tutorials/apple-sandbox.md",
    group: "tutorials",
  },
  {
    slug: "docker-sbx",
    title: "Docker Sandboxes (sbx)",
    navLabel: "Docker sbx",
    description:
      "backend: docker — Docker Desktop, sbx login, docker build, named sandbox lifecycle.",
    repoPath: "docs/tutorials/docker-sbx.md",
    group: "tutorials",
  },
] as const;

export function docsByGroup(group: DocGroup): DocEntry[] {
  return DOCS.filter((d) => d.group === group);
}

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
