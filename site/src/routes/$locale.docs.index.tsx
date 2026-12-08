import { createFileRoute } from "@tanstack/react-router";
import { Docs } from "../pages/Docs";
import { locale, pageHead } from "../lib/page-head";
import { overviewTopic } from "../lib/handbook";
import type { DocumentBody } from "../lib/catalog";
const overviews = import.meta.glob<DocumentBody>(
  "../generated/docs/*/koi.json",
  { import: "default" },
);
export const Route = createFileRoute("/$locale/docs/")({
  loader: async ({ params }) => {
    const lang = locale(params.locale);
    const body =
      await overviews[
        "../generated/docs/" + lang + "/" + overviewTopic + ".json"
      ]();
    return { lang, body };
  },
  head: ({ params }) => pageHead(params.locale, "docs"),
  component: () => <Docs {...Route.useLoaderData()} />,
});
