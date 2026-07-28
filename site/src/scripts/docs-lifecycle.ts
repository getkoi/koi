let observer: IntersectionObserver | null = null;
let initialized = false;
let docsNavScrollTop = 0;
const boundSearches = new WeakSet<HTMLElement>();

interface SearchEntry {
  title: string;
  navLabel: string;
  description: string;
  section: string;
  href: string;
  text: string;
}

let searchIndex: Promise<SearchEntry[]> | null = null;

function loadSearchIndex(): Promise<SearchEntry[]> {
  searchIndex ??= fetch("/docs/search.json").then((response) => {
    if (!response.ok) throw new Error(`docs search failed: ${response.status}`);
    return response.json() as Promise<SearchEntry[]>;
  });
  return searchIndex;
}

function escapeHtml(value: string): string {
  return value.replace(
    /[&<>"']/g,
    (character) =>
      ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[character] ??
      character,
  );
}

function bindSearch() {
  document.querySelectorAll<HTMLElement>("[data-docs-search]").forEach((root) => {
    if (boundSearches.has(root)) return;
    const input = root.querySelector<HTMLInputElement>("[data-docs-search-input]");
    const results = root.querySelector<HTMLElement>("[data-docs-search-results]");
    if (!input || !results) return;
    boundSearches.add(root);

    const close = () => {
      results.hidden = true;
      results.replaceChildren();
    };

    input.addEventListener("input", async () => {
      const query = input.value.trim().toLocaleLowerCase();
      if (query.length < 2) {
        close();
        return;
      }

      try {
        const terms = query.split(/\s+/).filter(Boolean);
        const entries = await loadSearchIndex();
        const matches = entries
          .map((entry) => {
            const title = `${entry.title} ${entry.navLabel}`.toLocaleLowerCase();
            const haystack =
              `${title} ${entry.description} ${entry.section} ${entry.text}`.toLocaleLowerCase();
            if (!terms.every((term) => haystack.includes(term))) return null;
            const score = terms.reduce(
              (total, term) => total + (title.includes(term) ? 4 : 0) + (entry.section.toLocaleLowerCase().includes(term) ? 2 : 0),
              0,
            );
            return { entry, score };
          })
          .filter((match): match is { entry: SearchEntry; score: number } => Boolean(match))
          .sort((a, b) => b.score - a.score || a.entry.title.localeCompare(b.entry.title))
          .slice(0, 8);

        results.innerHTML = matches.length
          ? matches
              .map(
                ({ entry }) =>
                  `<a href="${escapeHtml(entry.href)}"><strong>${escapeHtml(entry.title)}</strong><span>${escapeHtml(entry.section)} · ${escapeHtml(entry.description)}</span></a>`,
              )
              .join("")
          : '<p class="docs-search-empty">No matching documentation.</p>';
        results.hidden = false;
      } catch {
        results.innerHTML = '<p class="docs-search-empty">Search is unavailable.</p>';
        results.hidden = false;
      }
    });

    input.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        input.value = "";
        close();
        input.blur();
      }
      if (event.key === "ArrowDown") {
        const first = results.querySelector<HTMLAnchorElement>("a");
        if (first) {
          event.preventDefault();
          first.focus();
        }
      }
    });

    document.addEventListener("pointerdown", (event) => {
      if (!root.contains(event.target as Node)) close();
    });
  });
}

function focusSearchShortcut(event: KeyboardEvent) {
  if (
    event.key !== "/" ||
    event.metaKey ||
    event.ctrlKey ||
    event.altKey ||
    event.target instanceof HTMLInputElement ||
    event.target instanceof HTMLTextAreaElement
  ) {
    return;
  }
  const visibleInput = Array.from(
    document.querySelectorAll<HTMLInputElement>("[data-docs-search-input]"),
  ).find((input) => input.offsetParent !== null);
  if (!visibleInput) return;
  event.preventDefault();
  visibleInput.focus();
}

function syncDocsNavigation() {
  const currentPath =
    location.pathname.length > 1 ? location.pathname.replace(/\/$/, "") : location.pathname;
  document.querySelectorAll<HTMLAnchorElement>(".docs-nav a[href]").forEach((link) => {
    const linkPath = new URL(link.href, location.href).pathname.replace(/\/$/, "") || "/";
    if (linkPath === currentPath) link.setAttribute("aria-current", "page");
    else link.removeAttribute("aria-current");
  });

  const mobileLabel = document.querySelector<HTMLElement>(
    ".docs-nav-mobile .docs-nav a[aria-current='page']",
  )?.textContent?.trim();
  const summary = document.querySelector<HTMLElement>("[data-docs-nav-summary]");
  if (summary && mobileLabel) summary.textContent = `${mobileLabel} · menu`;
}

function rememberDocsNavScroll() {
  const nav = document.querySelector<HTMLElement>("[data-docs-nav-scroll]");
  if (nav) docsNavScrollTop = nav.scrollTop;
}

function restoreDocsNavScroll() {
  const nav = document.querySelector<HTMLElement>("[data-docs-nav-scroll]");
  if (!nav) return;
  nav.scrollTop = docsNavScrollTop;
  requestAnimationFrame(() => {
    nav.scrollTop = docsNavScrollTop;
  });
}

function stageScrollRoot(): HTMLElement | null {
  const stage = document.querySelector<HTMLElement>(".site-stage__inner");
  if (!stage) return null;
  return getComputedStyle(stage).overflowY === "visible" ? null : stage;
}

function activate(link: HTMLAnchorElement) {
  const toc = link.closest<HTMLElement>(".docs-toc");
  if (!toc) return;
  toc.querySelectorAll<HTMLAnchorElement>('a[aria-current="location"]').forEach((current) => {
    current.removeAttribute("aria-current");
  });
  link.setAttribute("aria-current", "location");

  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const targetTop = link.offsetTop - toc.clientHeight / 2 + link.clientHeight / 2;
  toc.scrollTo({ top: Math.max(0, targetTop), behavior: reduced ? "auto" : "smooth" });
}

function initScrollspy() {
  observer?.disconnect();
  observer = null;

  const toc = document.querySelector<HTMLElement>(".docs-toc");
  if (!toc) return;

  const links = Array.from(toc.querySelectorAll<HTMLAnchorElement>("a[data-toc-id]"));
  const byId = new Map(links.map((link) => [link.dataset.tocId, link]));
  const headings = links
    .map((link) => document.getElementById(link.dataset.tocId ?? ""))
    .filter((heading): heading is HTMLElement => Boolean(heading));
  if (!headings.length) return;

  const hashLink = byId.get(decodeURIComponent(location.hash.slice(1)));
  activate(hashLink ?? links[0]);

  observer = new IntersectionObserver(
    (entries) => {
      const entering = entries
        .filter((entry) => entry.isIntersecting)
        .sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top);
      const heading = entering.at(-1)?.target as HTMLElement | undefined;
      const link = heading ? byId.get(heading.id) : undefined;
      if (link) activate(link);
    },
    {
      root: stageScrollRoot(),
      rootMargin: "-8% 0px -78% 0px",
      threshold: [0, 1],
    },
  );
  headings.forEach((heading) => observer?.observe(heading));
}

export function initDocsLifecycle() {
  if (initialized) return;
  initialized = true;
  document.addEventListener("koi:page-ready", () => {
    restoreDocsNavScroll();
    syncDocsNavigation();
    initScrollspy();
    bindSearch();
  });
  document.addEventListener("koi:before-swap", () => {
    rememberDocsNavScroll();
    observer?.disconnect();
  });
  document.addEventListener("keydown", focusSearchShortcut);
  syncDocsNavigation();
  initScrollspy();
  bindSearch();
}
