// Plain <a href> links (page copy, the rendered Markdown, cards) get the
// same treatment as the router's <Link>: hovering, touching or focusing one
// preloads the page, and a click swaps it in place instead of reloading the
// whole document, the bundle and the pond.
import type { AnyRouter } from "@tanstack/react-router";
import { legacyTarget } from "../lib/legacy";
import { rewriteInput } from "../lib/i18n";

const intentDelay = 50;

export function sitePath(anchor: HTMLAnchorElement | null, router: AnyRouter) {
  if (!anchor || anchor.hasAttribute("download")) return;
  if (anchor.target && anchor.target !== "_self") return;
  const url = new URL(anchor.href, window.location.href);
  if (url.origin !== window.location.origin) return;
  // Files such as /llms.txt or /read/…/x.md, and old paths the server
  // redirects, need a real request.
  if (/\.[a-z0-9]+$/i.test(url.pathname) || legacyTarget(url.pathname)) return;
  const route = rewriteInput({ url: new URL(url) }).pathname,
    [, params, found] = router.getMatchedRoutes(route);
  // No route, or only the catch-all: the server's 404 page answers it.
  if (!found || (found.path !== "/" && params["**"])) return;
  return { url, route };
}

export function routePlainLinks(router: AnyRouter) {
  const listeners = new AbortController(),
    { signal } = listeners;
  let timer = 0;
  const href = (url: URL) => url.pathname + url.search + url.hash;
  const target = (event: Event) =>
    event.target instanceof Element
      ? event.target.closest<HTMLAnchorElement>("a[href]")
      : null;
  const preload = (anchor: HTMLAnchorElement | null) => {
    const site = sitePath(anchor, router);
    if (site) router.preloadRoute({ to: site.route }).catch(() => {});
  };

  document.addEventListener(
    "click",
    (event) => {
      if (event.defaultPrevented || event.button !== 0) return;
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey)
        return;
      const url = sitePath(target(event), router)?.url;
      if (!url) return;
      const here = window.location;
      // Same page, new anchor: let the browser scroll to it.
      if (url.pathname === here.pathname && url.search === here.search && url.hash)
        return;
      event.preventDefault();
      router.navigate({ href: href(url) });
    },
    { signal },
  );
  document.addEventListener(
    "pointerover",
    (event) => {
      if (event.pointerType !== "mouse") return;
      const anchor = target(event);
      window.clearTimeout(timer);
      if (anchor) timer = window.setTimeout(() => preload(anchor), intentDelay);
    },
    { signal },
  );
  document.addEventListener("touchstart", (event) => preload(target(event)), {
    passive: true,
    signal,
  });
  document.addEventListener("focusin", (event) => preload(target(event)), {
    signal,
  });
  return () => {
    window.clearTimeout(timer);
    listeners.abort();
  };
}
