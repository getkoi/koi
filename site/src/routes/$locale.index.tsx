import { createFileRoute } from "@tanstack/react-router";
import { Home } from "../pages/Home";
import { locale, pageHead } from "../lib/page-head";
export const Route = createFileRoute("/$locale/")({
  beforeLoad: ({ params }) => {
    locale(params.locale);
  },
  head: ({ params }) => pageHead(params.locale, "home"),
  component: () => <Home lang={locale(Route.useParams().locale)} />,
});
