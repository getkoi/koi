import { createFileRoute } from "@tanstack/react-router";
import { Docs } from "../pages/Docs";
import { locale, pageHead } from "../lib/page-head";
export const Route = createFileRoute("/$locale/docs/")({
  beforeLoad: ({ params }) => {
    locale(params.locale);
  },
  head: ({ params }) => pageHead(params.locale, "docs"),
  component: () => <Docs lang={locale(Route.useParams().locale)} />,
});
