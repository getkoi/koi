import { createFileRoute, notFound } from "@tanstack/react-router";
import { Doc } from "../pages/Docs";
import { locale } from "../lib/page-head";
import { metadata, paths, structured, words } from "../lib/site";
import { topicPath } from "../lib/i18n";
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
export const Route = createFileRoute("/$locale/guides/$")({
  loader: async ({ params }) => {
    const lang = locale(params.locale),
      id = "guides/" + params._splat;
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
          topicPath(d.lang, d.topic.id),
          d.topic.title,
          d.topic.description,
          {
            data: [
              structured.breadcrumbs([
                ["Koi", paths[d.lang].home],
                [words[d.lang].guides, paths[d.lang].guides],
                [d.topic.title, topicPath(d.lang, d.topic.id)],
              ]),
            ],
          },
        )
      : {},
  component: () => <Doc {...Route.useLoaderData()} />,
});
