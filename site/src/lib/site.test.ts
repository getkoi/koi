import { expect, test } from "vitest";
import { metadata, shareImage, structured } from "./site";

test("pages carry the share card and an x-default alternate", () => {
  const head = metadata("en", "/en/pricing", "Pricing", "Free.");
  const meta = Object.fromEntries(
    head.meta.flatMap((m) => ("property" in m ? [[m.property, m.content]] : [])),
  );
  expect(meta["og:image"]).toBe(shareImage.url);
  expect(meta["og:image:width"]).toBe("1200");
  expect(meta["og:type"]).toBe("website");
  expect(meta["og:locale:alternate"]).toBe("pt_BR");
  const xDefault = head.links.find((l) => l.hrefLang === "x-default");
  expect(xDefault?.href).toBe("https://www.getkoi.dev/preco");
});

test("structured data is valid JSON and cannot close its script tag", () => {
  const head = metadata("pt", "/docs/x", "X", "Y", {
    data: [structured.breadcrumbs([["</script><b>", "/"]])],
  });
  const [script] = head.scripts;
  expect(script.type).toBe("application/ld+json");
  expect(script.children).not.toContain("</script>");
  const data = JSON.parse(script.children);
  expect(data["@context"]).toBe("https://schema.org");
  expect(data.itemListElement[0].name).toBe("</script><b>");
});
