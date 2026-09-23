function assert(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}

type DeployConfig = {
  framework?: string;
  install?: string;
  build?: string;
  runtime?: { entrypoint?: string };
};

Deno.test("Deno Deploy uses the Next.js framework preset from source", async () => {
  const site = JSON.parse(
    await Deno.readTextFile(new URL("../../deno.json", import.meta.url)),
  ) as { deploy: DeployConfig; exclude?: string[] };
  const root = JSON.parse(
    await Deno.readTextFile(new URL("../../../deno.json", import.meta.url)),
  ) as { deploy: DeployConfig };

  assert(
    !site.exclude?.includes(".next"),
    "site/deno.json must not top-level exclude .next; the Next finalizer reads standalone from there",
  );

  for (const [label, deploy] of [
    ["site/deno.json", site.deploy],
    ["deno.json", root.deploy],
  ] as const) {
    assert(deploy.framework === "nextjs", `${label} must pin framework nextjs`);
    assert(
      deploy.install?.includes("npm") && deploy.install.includes("--include=dev"),
      `${label} must npm install with devDependencies (theme CLI and Tailwind)`,
    );
    assert(
      deploy.build?.includes("build:next"),
      `${label} must build Next without the Astryx theme CLI`,
    );
    assert(
      deploy.runtime?.entrypoint === undefined,
      `${label} must not set a custom runtime entrypoint`,
    );
  }
});
