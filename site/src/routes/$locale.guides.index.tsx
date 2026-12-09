import { createFileRoute } from "@tanstack/react-router";
import { Guides } from "../pages/Guides";
import { locale, pageHead } from "../lib/page-head";
export const Route = createFileRoute("/$locale/guides/")({
  loader: ({ params }) => ({ lang: locale(params.locale) }),
  head: ({ params }) => pageHead(params.locale, "guides"),
  component: () => <Guides {...Route.useLoaderData()} />,
});
