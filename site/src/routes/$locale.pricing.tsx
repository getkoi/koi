import { createFileRoute } from "@tanstack/react-router";
import { Pricing } from "../pages/Pricing";
import { locale, pageHead } from "../lib/page-head";
export const Route = createFileRoute("/$locale/pricing")({
  beforeLoad: ({ params }) => {
    locale(params.locale);
  },
  head: ({ params }) => pageHead(params.locale, "pricing"),
  component: () => <Pricing lang={locale(Route.useParams().locale)} />,
});
