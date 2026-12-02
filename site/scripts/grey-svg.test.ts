import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { greyPath, greySources, greySvg } from "./grey-svg.ts";

test("the grey yoru copies match their colour sources", () => {
  for (const name of greySources)
    expect(readFileSync(greyPath(name), "utf8")).toBe(
      greySvg(readFileSync(`public/${name}.svg`, "utf8")),
    );
});

test("grey conversion uses the CSS grayscale weights", () => {
  expect(greySvg('fill="#e64553"')).toBe('fill="#686868"');
  expect(greySvg('fill="var(--accent, #FFFFFF)"')).toBe(
    'fill="var(--accent, #ffffff)"',
  );
});
