import { createFileRoute } from "@tanstack/react-router";
import { Recipes } from "../pages/Recipes";
import { locale, pageHead } from "../lib/page-head";
export const Route = createFileRoute("/$locale/recipes/")({
  loader: async ({ params }) => {
    const lang = locale(params.locale);
    const data =
      lang === "pt"
        ? await import("../generated/recipes-pt.json")
        : await import("../generated/recipes-en.json");
    return {
      lang,
      kind: "sensor" as const,
      recipes: data.default.filter((r) => r.kind === "sensor"),
    };
  },
  head: ({ params }) => pageHead(params.locale, "recipes"),
  component: () => <Recipes {...Route.useLoaderData()} />,
});
