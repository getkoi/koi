import { createRouter } from "@tanstack/react-router";
import { rewriteInput, rewriteOutput } from "./lib/i18n";
import { routeTree } from "./routeTree.gen";

export function getRouter() {
  return createRouter({
    routeTree,
    rewrite: { input: rewriteInput, output: rewriteOutput },
    scrollRestoration: true,
    // Hovering or touching a link fetches the next page's code and data, and
    // its loader starts the main image, so the page is ready on click.
    defaultPreload: "intent",
  });
}
declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof getRouter>;
  }
}
