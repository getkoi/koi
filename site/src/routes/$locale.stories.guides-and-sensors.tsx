import { createFileRoute } from "@tanstack/react-router";
import { Article } from "../pages/Stories";
import { locale, pageHead } from "../lib/page-head";
export const Route = createFileRoute("/$locale/stories/guides-and-sensors")({
  beforeLoad: ({ params }) => {
    locale(params.locale);
  },
  head: ({ params }) => pageHead(params.locale, "sensors"),
  component: () => (
    <Article lang={locale(Route.useParams().locale)} story="sensors" />
  ),
});
