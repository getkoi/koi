import type { TransitionBeforeSwapEvent } from "astro:transitions/client";
import { surfaceFromPath } from "../lib/surface";

const THEME_KEY = "koi-theme";
const HOURS = ["yoru", "yoi", "asa", "hiru"] as const;
const THEME_COLORS: Record<ThemeHour, string> = {
  yoru: "#131a2a",
  yoi: "#232839",
  asa: "#353648",
  hiru: "#e5edff",
};
const THEME_LABELS: Record<ThemeHour, string> = {
  yoru: "yoru (night)",
  yoi: "yoi (evening)",
  asa: "asa (morning)",
  hiru: "hiru (day)",
};

type ThemeHour = (typeof HOURS)[number];

let initialized = false;
const boundThemeButtons = new WeakSet<HTMLButtonElement>();

function isThemeHour(value: string | null | undefined): value is ThemeHour {
  return HOURS.includes(value as ThemeHour);
}

function storedTheme(): ThemeHour | null {
  try {
    const value = localStorage.getItem(THEME_KEY);
    return isThemeHour(value) ? value : null;
  } catch {
    return null;
  }
}

function currentTheme(): ThemeHour {
  const current = document.documentElement.dataset.theme;
  if (isThemeHour(current)) return current;
  return storedTheme() ?? (matchMedia("(prefers-color-scheme: light)").matches ? "hiru" : "yoru");
}

function updateThemeMeta(root: ParentNode, theme: ThemeHour) {
  root
    .querySelector<HTMLMetaElement>('meta[name="theme-color"]')
    ?.setAttribute("content", THEME_COLORS[theme]);
}

function updateThemeControls(theme: ThemeHour) {
  const next = HOURS[(HOURS.indexOf(theme) + 1) % HOURS.length];
  document.querySelectorAll<HTMLButtonElement>(".theme-toggle").forEach((button) => {
    button.setAttribute("aria-label", `Switch to ${THEME_LABELS[next]}`);
    button.setAttribute(
      "title",
      `Theme: ${THEME_LABELS[theme]} — click for ${THEME_LABELS[next]}`,
    );
  });
}

function applyTheme(theme: ThemeHour, persist = false, announce = true) {
  document.documentElement.dataset.theme = theme;
  updateThemeMeta(document, theme);
  updateThemeControls(theme);

  if (persist) {
    try {
      localStorage.setItem(THEME_KEY, theme);
    } catch {
      // Storage is optional; the live document still receives the theme.
    }
  }

  if (announce) {
    document.dispatchEvent(new CustomEvent("koi:theme-change", { detail: { theme } }));
  }
}

function bindThemeControls() {
  const theme = currentTheme();
  applyTheme(theme, false, false);

  document.querySelectorAll<HTMLButtonElement>(".theme-toggle").forEach((button) => {
    if (boundThemeButtons.has(button)) return;
    boundThemeButtons.add(button);
    button.addEventListener("click", () => {
      const current = currentTheme();
      applyTheme(HOURS[(HOURS.indexOf(current) + 1) % HOURS.length], true);
    });
  });
}

function updateCurrentSurface() {
  const pathname = location.pathname;
  const onLlms = pathname === "/llms.txt" || pathname.endsWith("/llms.txt");
  document.querySelectorAll<HTMLAnchorElement>(".icon-rail__link").forEach((link) => {
    const href = link.getAttribute("href");
    const isLlmsLink = href === "/llms.txt";
    const isHome = href === "/";
    const current = onLlms
      ? isLlmsLink
      : isHome
        ? pathname === "/" || pathname === ""
        : !isLlmsLink && link.dataset.surface === surfaceFromPath(pathname);
    if (current) link.setAttribute("aria-current", "page");
    else link.removeAttribute("aria-current");
  });
}

function currentRailCollapsed() {
  return (
    document.documentElement.dataset.railCollapsed ??
    document.querySelector<HTMLElement>(".site-shell")?.dataset.railCollapsed ??
    "true"
  );
}

function prepareSwap(event: TransitionBeforeSwapEvent) {
  const theme = currentTheme();
  event.newDocument.documentElement.dataset.theme = theme;
  updateThemeMeta(event.newDocument, theme);
  const railCollapsed = currentRailCollapsed();
  event.newDocument.documentElement.dataset.railCollapsed = railCollapsed;
  const newShell = event.newDocument.querySelector<HTMLElement>(".site-shell");
  if (newShell) newShell.dataset.railCollapsed = railCollapsed;
  document.dispatchEvent(new CustomEvent("koi:before-swap"));
}

function pageLoad() {
  bindThemeControls();
  updateCurrentSurface();
  document.dispatchEvent(new CustomEvent("koi:page-ready"));
}

export function initSiteLifecycle() {
  if (initialized) return;
  initialized = true;

  document.addEventListener("astro:before-swap", prepareSwap as EventListener);
  document.addEventListener("astro:page-load", pageLoad);
  document.addEventListener("koi:rail-ready", bindThemeControls);

  globalThis.addEventListener("storage", (event) => {
    if (event.key !== THEME_KEY) return;
    if (isThemeHour(event.newValue)) applyTheme(event.newValue, false);
  });

  const colorScheme = matchMedia("(prefers-color-scheme: light)");
  colorScheme.addEventListener?.("change", () => {
    if (!storedTheme()) applyTheme(colorScheme.matches ? "hiru" : "yoru", false);
  });

  pageLoad();
}
