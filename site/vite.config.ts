import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { wgslVitePlugin } from "@vgpu/wgsl/loader-vite";
import { tanstackStart } from "@tanstack/react-start/plugin/vite";
import { nitro } from "nitro/vite";
import { routeRules } from "./scripts/hosting.ts";
import { generateContent } from "./scripts/content.ts";
import { legacyTarget } from "./src/lib/legacy.ts";

export default defineConfig(() => {
  const urls = generateContent();
  return {
    plugins: [
      {
        name: "koi-content",
        configureServer(server) {
          server.watcher.add(["src/content", "src/data"]);
          server.watcher.on("change", (file) => {
            if (/\/src\/(content|data)\//.test(file)) {
              generateContent();
              server.ws.send({ type: "full-reload" });
            }
          });
          server.middlewares.use((req, res, next) => {
            const url = new URL(req.url || "/", "http://localhost"),
              dest = legacyTarget(url.pathname);
            if (!dest) return next();
            const target = new URL(dest, url);
            res.writeHead(308, {
              location: target.pathname + url.search + target.hash,
            });
            res.end();
          });
        },
      },
      tanstackStart({
        router: {
          codeSplittingOptions: { defaultBehavior: [["loader", "component"]] },
        },
        pages: urls.map((path) => ({ path })),
        prerender: {
          enabled: true,
          autoStaticPathsDiscovery: false,
          crawlLinks: false,
          concurrency: 3,
          failOnError: true,
        },
      }),
      // Nitro builds the server and the deploy output: the Vercel preset on
      // Vercel, a Node server elsewhere (`pnpm start`). The route rules carry
      // the old-URL redirects and the cache headers.
      nitro({ routeRules: routeRules() }),
      react(),
      wgslVitePlugin({ minify: true }),
    ],
    // The koi's worker imports its shader as a .wgsl module too.
    worker: {
      format: "es" as const,
      plugins: () => [wgslVitePlugin({ minify: true })],
    },
    server: { host: "127.0.0.1", port: 3000 },
  };
});
