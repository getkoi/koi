// @ts-check
import { defineConfig } from 'astro/config';

// The junji landing page — a single, static, content-led surface.
// No integrations by design: the site ships as hand-authored HTML/CSS/JS,
// matching the framework-free spirit of the repo's interactive guides.
//
// Served at root. If this is ever deployed under a subpath (e.g. GitHub
// project Pages at /junji), set `base` here and reference assets via
// import.meta.env.BASE_URL.
export default defineConfig({
  compressHTML: true,
});
