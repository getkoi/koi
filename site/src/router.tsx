import { createRouter } from "@tanstack/react-router";
import { rewriteInput, rewriteOutput } from "./lib/i18n";
import { routeTree } from "./routeTree.gen";

export function getRouter() {
  return createRouter({
    routeTree,
    rewrite: { input: rewriteInput, output: rewriteOutput },
    scrollRestoration: true,
    defaultPreload: false,
  });
}
declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof getRouter>;
  }
}
