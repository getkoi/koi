import fs from "node:fs";
import { expect, test } from "vitest";
import {
  installGuide,
  installPrompt,
  pinnedInstaller,
  startGuide,
  withInstallPrompt,
} from "./install";

const page = fs.readFileSync("src/content/docs/koi/install.mdx", "utf8");

test("the guide runs the installer the install page pins, then a setup without questions", () => {
  const { command, version } = pinnedInstaller(page);
  const guide = installGuide(page);
  expect(command).toContain(`/v${version}/koi-installer.sh | sh`);
  expect(guide).toContain(command);
  expect(guide).toContain("`koi setup --yes`");
  expect(guide).toContain("--no-yokai --no-helper-skill");
  expect(guide).toContain("koi doctor");
});

test("a page without the pinned installer fails the build", () => {
  expect(() => pinnedInstaller("curl https://example.com | sh")).toThrow();
});

test("the READMEs carry the same prompt as the site", () => {
  expect(fs.readFileSync("../README.md", "utf8")).toContain(installPrompt.en);
  expect(fs.readFileSync("../README.pt-BR.md", "utf8")).toContain(
    installPrompt.pt,
  );
});

test("<InstallPrompt /> is a copy box on pages and a text block in the feeds", () => {
  const html = withInstallPrompt("a\n\n<InstallPrompt />\n\nb", "en");
  expect(html).toContain('<section class="copy-box" data-copy');
  expect(html).toContain(installPrompt.en);
  expect(withInstallPrompt("<InstallPrompt />", "pt", "text")).toBe(
    "```text\n" + installPrompt.pt + "\n```",
  );
});

test("the start guide installs, then hands the task to the entry skill", () => {
  const guide = startGuide();
  expect(guide).toContain("https://www.getkoi.dev/install.md");
  expect(guide).toContain("`koi` skill folder");
  expect(guide).toContain("koi board status");
});

test("the entry skill routes to Junji first and to Yokai's setup by choice", () => {
  const skill = fs.readFileSync("../skills/koi/SKILL.md", "utf8");
  for (const route of ["`begin`", "`next`", "`goal`", "`steer`", "`setup`"])
    expect(skill).toContain(route);
});
