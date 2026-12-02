import { createFileRoute } from "@tanstack/react-router";
import { Stories } from "../pages/Stories";
import { locale, pageHead } from "../lib/page-head";
export const Route = createFileRoute("/$locale/stories/")({
  beforeLoad: ({ params }) => {
    locale(params.locale);
  },
  head: ({ params }) => pageHead(params.locale, "stories"),
  component: () => <Stories lang={locale(Route.useParams().locale)} />,
});
