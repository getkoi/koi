import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { boneCount } from "./koi-rig";
import { skinPadding } from "./koi-skin-protocol";

// The WGSL file cannot import the rig's constants: keep them in step here.
const wgsl = readFileSync(new URL("./koi-mesh.wgsl", import.meta.url), "utf8");

test("the WebGPU shader has the rig's bone count", () => {
  expect(wgsl).toContain(`const BONES = ${boneCount};`);
  expect(wgsl).toContain(`vertebrae: array<vec4f, ${boneCount}>`);
});

test("the WebGPU shader has the skin's margin", () => {
  expect(wgsl).toContain(
    `const MARGIN = vec2f(${skinPadding.x}, ${skinPadding.y});`,
  );
});
