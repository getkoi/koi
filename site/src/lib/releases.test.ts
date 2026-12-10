import { expect, test } from "vitest";
import { releasesApi, releasesResponse, slim } from "./releases";

const github = [
  {
    tag_name: "v1.0.0-alpha.2",
    draft: false,
    prerelease: true,
    body: "changelog",
    author: { login: "someone" },
    assets: [
      { name: "koi-installer.sh", browser_download_url: "https://example.com" },
      { name: "dist-manifest.json", size: 10 },
    ],
  },
  { tag_name: "v0.9.0", assets: [] },
  { name: "no tag" },
];

test("the list keeps only the fields koi reads", () => {
  expect(slim(github)).toEqual([
    {
      tag_name: "v1.0.0-alpha.2",
      draft: false,
      prerelease: true,
      assets: [{ name: "koi-installer.sh" }, { name: "dist-manifest.json" }],
    },
    { tag_name: "v0.9.0", draft: false, prerelease: false, assets: [] },
  ]);
  expect(() => slim({ message: "rate limit exceeded" })).toThrow();
});

test("the site asks GitHub with its token and lets the CDN keep the answer", async () => {
  let asked: [string, RequestInit | undefined] | undefined;
  const get = (async (url: string, init?: RequestInit) => {
    asked = [url, init];
    return Response.json(github);
  }) as typeof fetch;
  const response = await releasesResponse("secret", get);
  expect(asked?.[0]).toBe(releasesApi);
  expect(asked?.[1]?.headers).toMatchObject({ authorization: "Bearer secret" });
  expect(response.status).toBe(200);
  expect(response.headers.get("cache-control")).toContain("s-maxage=300");
  expect(await response.json()).toHaveLength(2);
});

test("a refused or broken lookup is a 502 that is never cached", async () => {
  const refused = (async () =>
    Response.json({ message: "rate limit" }, { status: 403 })) as typeof fetch;
  const broken = (async () => {
    throw new Error("offline");
  }) as typeof fetch;
  for (const get of [refused, broken]) {
    const response = await releasesResponse(undefined, get);
    expect(response.status).toBe(502);
    expect(response.headers.get("cache-control")).toBe("no-store");
  }
  const noToken = (async (_: string, init?: RequestInit) => {
    expect(init?.headers).not.toHaveProperty("authorization");
    return Response.json([]);
  }) as typeof fetch;
  expect((await releasesResponse(undefined, noToken)).status).toBe(200);
});
