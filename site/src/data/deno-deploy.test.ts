function assert(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}

type DeployConfig = {
  framework?: string;
  install?: string;
  build?: string;
  runtime?: { entrypoint?: string; cwd?: string; type?: string };
};

Deno.test("Deno Deploy uses the Next.js framework preset from the site app", async () => {
  const site = JSON.parse(
    await Deno.readTextFile(new URL("../../deno.json", import.meta.url)),
  ) as { deploy: DeployConfig; exclude?: string[] };

  assert(
    !site.exclude?.includes(".next"),
    "site/deno.json must not top-level exclude .next; the Next finalizer reads standalone from there",
  );
  assert(site.deploy.framework === "nextjs", "site/deno.json must pin framework nextjs");
  assert(
    site.deploy.install?.includes("npm") && site.deploy.install.includes("--include=dev"),
    "site/deno.json must npm install with devDependencies",
  );
  assert(
    site.deploy.build?.includes("build:next"),
    "site/deno.json must build Next without the Astryx theme CLI",
  );
  assert(
    site.deploy.runtime?.entrypoint === undefined,
    "site/deno.json must not set a custom runtime; the nextjs preset owns it",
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
