import { createFileRoute } from "@tanstack/react-router";
import { Recipes } from "../pages/Recipes";
import { locale, pageHead } from "../lib/page-head";
export const Route = createFileRoute("/$locale/recipes/sandbox")({
  loader: async ({ params }) => {
    const lang = locale(params.locale);
    const data =
      lang === "pt"
        ? await import("../generated/recipes-pt.json")
        : await import("../generated/recipes-en.json");
    return {
      lang,
      kind: "sandbox" as const,
      recipes: data.default.filter((r) => r.kind === "sandbox"),
    };
  },
  head: ({ params }) => pageHead(params.locale, "sandboxRecipes"),
  component: () => <Recipes {...Route.useLoaderData()} />,
});
