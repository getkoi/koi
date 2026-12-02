import { expect, test } from "bun:test";
import { checkDiagrams } from "./content.ts";

const figure = (label: string) =>
  `<figure class="diagram"><figcaption id="c">${label}</figcaption><svg viewBox="0 0 640 80" role="img" aria-labelledby="t d"><title id="t">${label}</title><desc id="d">${label}</desc></svg></figure>`;

test("a diagram needs a counterpart in each language", () => {
  expect(() => checkDiagrams("x", figure("Run"), figure("Execução"))).not.toThrow();
  expect(() => checkDiagrams("x", figure("Run"), "")).toThrow("1 English diagrams, 0 Portuguese");
});

test("a diagram must be accessible and stay one HTML block", () => {
  expect(() => checkDiagrams("x", figure("Run").replace(' role="img"', ""), figure("Execução"))).toThrow("role");
  expect(() => checkDiagrams("x", figure("Run").replace("<title", "\n\n<title"), figure("Execução"))).toThrow("blank line");
  expect(() => checkDiagrams("x", figure("Run").replace(/<desc.*<\/desc>/, ""), figure("Execução"))).toThrow("<desc>");
});
