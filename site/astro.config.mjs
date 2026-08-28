// @ts-check
import { defineConfig } from 'astro/config';
import deno from '@deno/astro-adapter';
import mdx from '@astrojs/mdx';
import react from '@astrojs/react';
import tailwindcss from '@tailwindcss/vite';
import { satteri } from '@astrojs/markdown-satteri';
import {
  mermaidFramesPlugin,
  docsBlockquotePlugin,
  docsCodeFramesPlugin,
} from './src/lib/satteri-plugins.mjs';

// The koi site — product homepage (`/`), junji method landing (`/junji`),
// yokai brand page (`/yokai`), and docs reading room (`/docs`) from
// site-owned MDX.
//
// Deno Deploy via @deno/astro-adapter. All current routes are prerendered.
// If this is ever deployed under a subpath, set `base` and use
// import.meta.env.BASE_URL for assets.
export default defineConfig({
  site: 'https://koi.deno.dev',
  output: 'server',
  adapter: deno({
    port: 8085,
    hostname: '0.0.0.0',
    start: true,
  }),
  compressHTML: true,
  integrations: [mdx(), react({ experimentalReactChildren: true })],
  vite: {
    plugins: [tailwindcss()],
  },
  markdown: {
    syntaxHighlight: {
      type: 'shiki',
      excludeLangs: ['mermaid'],
    },
    shikiConfig: {
      themes: { light: 'github-light', dark: 'github-dark' },
      defaultColor: false,
    },
    processor: satteri({
      hastPlugins: [
        mermaidFramesPlugin(),
        docsCodeFramesPlugin(),
        docsBlockquotePlugin(),
      ],
    }),
  },
});
