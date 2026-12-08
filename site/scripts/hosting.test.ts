import { expect, test } from "vitest";
import { legacyTarget } from "../src/lib/legacy";
import { isMedia, redirects, routeRules } from "./hosting";

// Each literal redirect must agree with legacyTarget, the rule the dev
// server and the client router apply.
test("literal redirects agree with legacyTarget", () => {
  for (const [source, destination] of redirects()) {
    if (source.includes("**")) continue;
    expect(legacyTarget(source)).toBe(destination);
  }
});

test("prefix redirects agree with legacyTarget on samples", () => {
  const rules = routeRules();
  expect(rules["/junji/docs/**"].redirect?.to).toBe("/en/docs/junji/**");
  expect(legacyTarget("/junji/docs/next")).toBe("/en/docs/junji/next");
  expect(legacyTarget("/read/en/yokai/build.md")).toBe("/read/en/architecture/build-loop.md");
  expect(legacyTarget("/koi/docs")).toBe("/en/docs");
  expect(legacyTarget("/docs/koi")).toBe("/docs");
});

test("redirects are permanent", () => {
  for (const rule of Object.values(routeRules()))
    if (rule.redirect) expect(rule.redirect.status).toBe(308);
});

test("art and photos get a day of cache, pages none", () => {
  expect(isMedia("/art/verbs/next-card-320.webp")).toBe(true);
  expect(isMedia("/blog/harvest-engineering/01-fertile-soil.webp")).toBe(true);
  expect(isMedia("/yoru-koi-grey.svg")).toBe(true);
  expect(isMedia("/en/docs/junji")).toBe(false);
  expect(isMedia("/llms.txt")).toBe(false);
  const rules = routeRules();
  expect(rules["/art/**"].headers?.["cache-control"]).toContain("max-age=86400");
  expect(rules["/yoru-kitsune-grey.svg"].headers?.["cache-control"]).toContain("max-age=86400");
  expect(rules["/assets/**"].headers?.["cache-control"]).toContain("immutable");
});

test("every response carries the security headers", () => {
  const headers = routeRules()["/**"].headers ?? {};
  expect(headers["x-content-type-options"]).toBe("nosniff");
  expect(headers["referrer-policy"]).toBe("strict-origin-when-cross-origin");
  expect(headers["content-security-policy"]).toContain("default-src 'self'");
  expect(headers["content-security-policy"]).toContain("frame-ancestors 'none'");
});
