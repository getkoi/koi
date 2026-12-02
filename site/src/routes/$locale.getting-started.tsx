import { createFileRoute } from "@tanstack/react-router";
import { Guide } from "../pages/Guide";
import { locale, pageHead } from "../lib/page-head";
export const Route = createFileRoute("/$locale/getting-started")({
  beforeLoad: ({ params }) => {
    locale(params.locale);
  },
  head: ({ params }) => pageHead(params.locale, "guide"),
  component: () => <Guide lang={locale(Route.useParams().locale)} />,
});
