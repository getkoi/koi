import { createFileRoute, notFound, redirect } from "@tanstack/react-router";
import { overviewTopic } from "../lib/handbook";
import { Doc } from "../pages/Docs";
import { locale } from "../lib/page-head";
import { metadata, paths, structured, words } from "../lib/site";
import catalog from "../generated/catalog.json";
import {
  cardSrc,
  cardSrcSet,
  portraitOf,
  sizes,
  warmImage,
} from "../lib/images";
import type { DocumentBody } from "../lib/catalog";
const documents = import.meta.glob<DocumentBody>(
  "../generated/docs/**/*.json",
  { import: "default" },
);
export const Route = createFileRoute("/$locale/docs/$")({
  loader: async ({ params }) => {
    const lang = locale(params.locale),
      id = params._splat;
    if (id === overviewTopic)
      throw redirect({ to: "/$locale/docs", params: { locale: lang } });
    if (id?.startsWith("guides/"))
      throw redirect({
        to: "/$locale/guides/$",
        params: { locale: lang, _splat: id.slice("guides/".length) },
      });
    const topic = catalog[lang].find((t) => t.id === id);
    if (!topic) throw notFound();
    const card = portraitOf(topic.id);
    if (card) warmImage(cardSrc(card), cardSrcSet(card), sizes.portrait);
    const body =
      await documents["../generated/docs/" + lang + "/" + id + ".json"]();
    return { lang, topic, body };
  },
  head: ({ loaderData: d }) =>
    d
      ? metadata(
          d.lang,
          paths[d.lang].docs + "/" + d.topic.id,
          d.topic.title,
          d.topic.description,
          {
            data: [
              structured.breadcrumbs([
                ["Koi", paths[d.lang].home],
                [words[d.lang].docs, paths[d.lang].docs],
                [d.topic.title, paths[d.lang].docs + "/" + d.topic.id],
              ]),
            ],
          },
        )
      : {},
  component: () => <Doc {...Route.useLoaderData()} />,
});
