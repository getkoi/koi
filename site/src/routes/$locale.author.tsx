import { createFileRoute } from "@tanstack/react-router";
import { Author } from "../pages/Author";
import { locale, pageHead } from "../lib/page-head";
export const Route = createFileRoute("/$locale/author")({
  beforeLoad: ({ params }) => {
    locale(params.locale);
  },
  head: ({ params }) => pageHead(params.locale, "author"),
  component: () => <Author lang={locale(Route.useParams().locale)} />,
});
