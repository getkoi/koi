function assert(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}

type DeployConfig = {
  framework?: string;
  install?: string;
  build?: string;
  runtime?: { entrypoint?: string; cwd?: string; type?: string };
};

Deno.test("site deploy builds standalone and starts it without the nextjs finalizer", async () => {
  const site = JSON.parse(
    await Deno.readTextFile(new URL("../../deno.json", import.meta.url)),
  ) as { deploy: DeployConfig; exclude?: string[] };

  assert(
    !site.exclude?.includes(".next"),
    "site/deno.json must not top-level exclude .next",
  );
  assert(
    site.deploy.framework === undefined,
    "site must not pin framework nextjs; that finalizer looks for standalone in the app directory and has been failing in ~30s",
  );
  assert(
    site.deploy.install === "npm install",
    "site install must match Deno's documented npm install",
  );
  assert(
    site.deploy.build === "npm run build:next",
    "site must build Next without the Astryx theme CLI",
  );
  assert(
    site.deploy.runtime?.entrypoint === ".next/standalone/server.js",
    "site runtime must start the standalone server",
  );
  assert(
    site.deploy.runtime?.cwd === ".next/standalone",
    "site runtime cwd must be the standalone tree",
  );
  assert(
    !("type" in (site.deploy.runtime ?? {})),
    "deploy.runtime uses mode, not type; extra keys fail Deno's schema",
  );
});

Deno.test("repo-root deploy builds site and starts standalone, not a root Next app", async () => {
  const root = JSON.parse(
    await Deno.readTextFile(new URL("../../../deno.json", import.meta.url)),
  ) as { deploy: DeployConfig };

  assert(
    root.deploy.framework === undefined,
    "root deno.json must not pin framework nextjs; there is no Next app at the repo root",
  );
  assert(
    root.deploy.install?.includes("npm --prefix site"),
    "root install must target site/",
  );
  assert(
    root.deploy.build?.includes("build:next") && root.deploy.build.includes("site"),
    "root build must run site Next build",
  );
  assert(
    root.deploy.runtime?.entrypoint === "site/.next/standalone/server.js",
    "root runtime must start the site standalone server",
  );
  assert(
    root.deploy.runtime?.cwd === "site/.next/standalone",
    "root runtime cwd must be the standalone tree",
  );
});
