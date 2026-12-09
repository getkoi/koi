# Koi

The bilingual website for Koi. It lives in the `site/` folder of the koi repository, and `site/` is the Vercel root directory. It explains how Junji records a plan in the repository and how Yokai can execute prepared phases. The site includes a first-run prompt, documentation, sensor recipes, stories, and an author page.

## Run locally

Install Node.js 24 and pnpm 12 (the exact version is pinned in `packageManager`), then run from `site/`:

```sh
pnpm install --frozen-lockfile
pnpm dev
```

Open [localhost:3000](http://localhost:3000). Portuguese uses the root URL. US English starts at `/en`.

## Build and verify

```sh
pnpm run check
pnpm test
pnpm run validate:recipes
pnpm run build
pnpm start
```

TanStack Start and Vite prerender every published page, and [Nitro](https://nitro.build) builds the server and the deploy output. On Vercel, Nitro's `vercel` preset is picked automatically: the prerendered pages go to the CDN as static files, the old-URL redirects and the cache headers become CDN routes, and only unmatched requests reach the server function. Elsewhere the build writes a Node server to `.output/`; `pnpm start` runs it (set `HOST` and `PORT`). This local server does not answer byte-range requests, so Safari will not play the usage videos there; Vercel's CDN does. Run `NITRO_PRESET=vercel pnpm run build` to inspect the Vercel output in `.vercel/output/`.

The redirects and cache headers are Nitro route rules in `scripts/hosting.ts`. They must agree with `legacyTarget()` in `src/lib/legacy.ts`, which the dev server and the client router use; `scripts/hosting.test.ts` checks that. `vercel.json` only pins the install to pnpm 12.

`/releases.json` is the one route that runs on the server. `koi update` and the daily release notice read it to find the newest release without calling GitHub's API (framework ADR-0020). It asks GitHub for the release list and the CDN keeps the answer for five minutes; the logic is in `src/lib/releases.ts`. Set `GITHUB_TOKEN` in the Vercel project (a fine-grained token with no extra permissions is enough, since the repository is public): without it GitHub counts the requests against Vercel's shared addresses and can refuse them.

## Edit the site

- Read `DESIGN.md` before changing anything visual. It lists the colour tokens, type, components, motion and how to draw docs diagrams.
- React page templates live in `src/pages/`. Base UI supplies the navigation menus, workflow tabs, and copy controls.
- `src/lib/i18n.ts` maps each route in the generated TanStack route tree to both public pathnames. The same mapping drives router rewrites, language links, and metadata.
- Edit English technical references in `src/content/docs/` and the Portuguese equivalents in `src/content/pt/docs/`. Each topic has a stable ID across languages.
- Every English page declares one [Diátaxis](https://diataxis.fr) `kind` in its frontmatter, and the build fails without it. Pick by what the reader is doing: `tutorial` (learning by following one guided run), `how-to` (solving a task they already have), `reference` (looking up exact facts: commands, settings, verbs) or `explanation` (understanding why it works this way). Keep one kind per page; link to the page that has the other kind instead of mixing. The handbook rail groups each tool's pages by kind.
- The build creates `/llms.txt`, `/llms-pt.txt`, full-text editions, a sitemap, and individual Markdown documents. Edit their source content and the first-run prompt in `src/lib/site.ts`.
- Open `/docs?data=Worst` on the dev server for the long-text fixture. The controls also cover empty, single-item, and large catalogs.

## Contributing and license

See the repository's [CONTRIBUTING.md](../CONTRIBUTING.md) and [SECURITY.md](../SECURITY.md). The site is released under the [MIT License](../LICENSE).
