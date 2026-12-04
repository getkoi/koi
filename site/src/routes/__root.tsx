import {
  HeadContent,
  Outlet,
  Scripts,
  createRootRoute,
  useRouter,
  useRouterState,
} from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { Analytics } from "@vercel/analytics/react";
import { SpeedInsights } from "@vercel/speed-insights/react";
import { Footer, Header } from "../ui/Shell";
import { routePlainLinks } from "../ui/link-intent";
import { languageOf, languages, paths } from "../lib/site";
import interfaceFont from "@fontsource-variable/work-sans/files/work-sans-latin-wght-normal.woff2?url";
import readingFont from "@fontsource/spectral/files/spectral-latin-400-normal.woff2?url";
import css from "../site.css?url";

export const Route = createRootRoute({
  head: () => ({
    meta: [
      { charSet: "utf-8" },
      { name: "viewport", content: "width=device-width, initial-scale=1" },
      {
        name: "theme-color",
        media: "(prefers-color-scheme: light)",
        content: "#fafafa",
      },
      {
        name: "theme-color",
        media: "(prefers-color-scheme: dark)",
        content: "#181818",
      },
    ],
    links: [
      { rel: "stylesheet", href: css },
      { rel: "icon", href: "/art/mark.png" },
      { rel: "apple-touch-icon", href: "/apple-touch-icon.png" },
      {
        rel: "alternate",
        type: "text/plain",
        href: "/llms.txt",
        title: "Koi for language models",
      },
    ],
  }),
  shellComponent: Document,
  component: Outlet,
  notFoundComponent: Missing,
});
function Document({ children }: { children: React.ReactNode }) {
  const path = useRouterState({
      select: (s) => s.location.publicHref.split(/[?#]/)[0],
    }),
    lang = languageOf(path);
  // The first page settles in once; later client navigations swap in place.
  const [entering, setEntering] = useState(true);
  useEffect(() => {
    const done = window.setTimeout(() => setEntering(false), 400);
    return () => window.clearTimeout(done);
  }, []);
  const router = useRouter();
  useEffect(() => routePlainLinks(router), [router]);
  return (
    <html lang={languages[lang]}>
      <head>
        <link
          rel="preload"
          as="font"
          type="font/woff2"
          crossOrigin="anonymous"
          href={interfaceFont}
        />
        {path !== "/" && path !== "/en" && (
          <link
            rel="preload"
            as="font"
            type="font/woff2"
            crossOrigin="anonymous"
            href={readingFont}
          />
        )}
        <HeadContent />
      </head>
      <body>
        <Header lang={lang} path={path} />
        <main
          id="main"
          tabIndex={-1}
          data-entering={entering ? "" : undefined}
        >
          {children}
        </main>
        <Footer lang={lang} path={path} />
        <Scripts />
        <Analytics />
        <SpeedInsights />
      </body>
    </html>
  );
}
export function Missing() {
  const lang = languageOf(
    useRouterState({ select: (s) => s.location.publicHref.split(/[?#]/)[0] }),
  );
  return (
    <section className="wrap reading-head">
      <title>
        {lang === "pt" ? "Página não encontrada · Koi" : "Page not found · Koi"}
      </title>
      <meta name="robots" content="noindex" />
      <small className="eyebrow">404</small>
      <h1>{lang === "pt" ? "Página não encontrada" : "Page not found"}</h1>
      <a className="action primary" href={paths[lang].home}>
        {lang === "pt" ? "Voltar ao início" : "Back to Koi"}
      </a>
    </section>
  );
}
