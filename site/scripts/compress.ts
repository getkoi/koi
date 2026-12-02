import { readdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { brotliCompressSync, constants } from "node:zlib";

// Static hosts can compress independently. The bundled server serves these files directly.
const root = "dist/client";
for (const name of await readdir(root, { recursive: true })) {
  if (!/\.(?:html|css|js|json|md|txt|xml|svg)$/.test(name)) continue;
  const file = join(root, name),
    data = await readFile(file);
  if (data.length < 1024) continue;
  await writeFile(
    file + ".br",
    brotliCompressSync(data, {
      params: { [constants.BROTLI_PARAM_QUALITY]: 6 },
    }),
  );
}
