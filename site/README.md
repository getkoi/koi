# Koi

The bilingual website for Koi. It lives in the `site/` folder of the koi repository, and `site/` is the Vercel root directory. It explains how Junji records a plan in the repository and how Yokai can execute prepared phases. The site includes a first-run prompt, documentation, sensor recipes, stories, and an author page.

## Run locally

Install Bun 1.3.14 or later, then run from `site/`:

```sh
bun install --frozen-lockfile
bun run dev
```

Open [localhost:3000](http://localhost:3000). Portuguese uses the root URL. US English starts at `/en`.

## Build and verify

```sh
bun run check
bun test
bun run validate:recipes
bun run build
bun run start
```

TanStack Start and Vite prerender every published page. The Bun server serves the HTML and compressed assets from `dist/client`. It also handles redirects from the former site and uses the Start server entry for unmatched requests. Set `HOST` and `PORT` for your environment. Vercel serves `dist/client` as static files; `vercel.json` carries the same redirects as `src/lib/legacy.ts`. Run `bun scripts/vercel.ts` after changing them (a test fails when `vercel.json` is stale).

## Edit the site

- Read `DESIGN.md` before changing anything visual. It lists the colour tokens, type, components, motion and how to draw docs diagrams.
- React page templates live in `src/pages/`. Base UI supplies the navigation menus, workflow tabs, and copy controls.
- `src/lib/i18n.ts` maps each route in the generated TanStack route tree to both public pathnames. The same mapping drives router rewrites, language links, and metadata.
- Edit English technical references in `src/content/docs/` and the Portuguese equivalents in `src/content/pt/docs/`. Each topic has a stable ID across languages.
- The build creates `/llms.txt`, `/llms-pt.txt`, full-text editions, a sitemap, and individual Markdown documents. Edit their source content and the first-run prompt in `src/lib/site.ts`.
- Open `/docs?data=Worst` on the dev server for the long-text fixture. The controls also cover empty, single-item, and large catalogs.

## Contributing and license

See the repository's [CONTRIBUTING.md](../CONTRIBUTING.md) and [SECURITY.md](../SECURITY.md). The site is released under the [MIT License](../LICENSE).
