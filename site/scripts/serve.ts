import { resolve, sep, extname } from "node:path";
import { stat } from "node:fs/promises";
import { legacyTarget } from "../src/lib/legacy";
import { isMedia, mediaCache } from "./vercel";

const root = resolve("dist/client");
const entry = resolve("dist/server/server.js");
const handler = (await import(entry)).default;
const server = Bun.serve({
  port: Number(process.env.PORT || 3000),
  hostname: process.env.HOST || "127.0.0.1",
  async fetch(request) {
    const url = new URL(request.url);
    const redirect = legacyTarget(url.pathname);
    if (redirect) {
      const target = new URL(redirect, url);
      target.search = url.search;
      return Response.redirect(target, 308);
    }
    if (request.method === "GET" || request.method === "HEAD") {
      let pathname: string;
      try {
        pathname = decodeURIComponent(url.pathname);
      } catch {
        return new Response("Invalid URL", { status: 400 });
      }
      const file = resolve(
        root,
        "." + pathname + (extname(pathname) ? "" : "/index.html"),
      );
      if (
        file.startsWith(root + sep) &&
        (await stat(file).catch(() => null))?.isFile()
      ) {
        const acceptsBrotli = (request.headers.get("accept-encoding") || "")
          .split(",")
          .some((item) => {
            const [name, q] = item.trim().split(";");
            return (
              name === "br" && (!q || Number(q.trim().replace("q=", "")) > 0)
            );
          });
        const encoded =
          acceptsBrotli && (await Bun.file(file + ".br").exists());
        const blob = Bun.file(encoded ? file + ".br" : file);
        const headers = {
          "Content-Type": Bun.file(file).type,
          Vary: "Accept-Encoding",
          ...(encoded ? { "Content-Encoding": "br" } : {}),
          "Cache-Control": pathname.startsWith("/assets/")
            ? "public, max-age=31536000, immutable"
            : isMedia(pathname)
              ? mediaCache
              : "public, max-age=0, must-revalidate",
        };
        // Byte ranges for the usage videos (Safari will not play a video without them).
        const range = /^bytes=(\d*)-(\d*)$/.exec(
          request.headers.get("range") || "",
        );
        if (range && !encoded && (range[1] || range[2])) {
          const size = blob.size,
            start = range[1] ? Number(range[1]) : Math.max(0, size - Number(range[2])),
            end = range[1] && range[2] ? Math.min(Number(range[2]), size - 1) : size - 1;
          if (start > end || start >= size)
            return new Response(null, {
              status: 416,
              headers: { "Content-Range": `bytes */${size}` },
            });
          return new Response(
            request.method === "HEAD" ? null : blob.slice(start, end + 1),
            {
              status: 206,
              headers: {
                ...headers,
                "Accept-Ranges": "bytes",
                "Content-Range": `bytes ${start}-${end}/${size}`,
                "Content-Length": String(end - start + 1),
              },
            },
          );
        }
        return new Response(request.method === "HEAD" ? null : blob, {
          headers: { ...headers, "Accept-Ranges": encoded ? "none" : "bytes" },
        });
      }
    }
    return handler.fetch(request);
  },
});
console.log("Koi " + server.url);
