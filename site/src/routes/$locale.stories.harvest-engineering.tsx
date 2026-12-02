import { createFileRoute } from "@tanstack/react-router";
import { Article } from "../pages/Stories";
import { locale, pageHead } from "../lib/page-head";
export const Route = createFileRoute("/$locale/stories/harvest-engineering")({
  beforeLoad: ({ params }) => {
    locale(params.locale);
  },
  head: ({ params }) => pageHead(params.locale, "article"),
  component: () => <Article lang={locale(Route.useParams().locale)} />,
});
