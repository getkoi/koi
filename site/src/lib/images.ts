// Responsive sources and blurred placeholders for the site's raster art.
// scripts/image-variants.ts writes the files these names point at.
import placeholders from "../data/placeholders.json";
import { verbs } from "./verbs";

export const variantWidths = {
  card: [160, 320, 640],
  story: [480],
} as const;
// The card originals are kept as source art; the 640 variant replaces them
// on the page at about half the bytes. Story originals stay the widest size.
const originalWidth = { card: undefined, story: 768 } as const;

export const sizes = {
  portrait: "min(36vw, 17.5rem)",
  plate: "(max-width: 39rem) 46vw, 12rem",
  print: "2.5rem",
  story: "(max-width: 49rem) 92vw, 42rem",
} as const;

function srcSet(src: string, kind: keyof typeof variantWidths) {
  return [
    ...variantWidths[kind].map(
      (w) => src.replace(/\.webp$/, `-${w}.webp`) + ` ${w}w`,
    ),
    ...(originalWidth[kind] ? [`${src} ${originalWidth[kind]}w`] : []),
  ].join(", ");
}

// The key for the placeholder; pages load cardSrc() and cardSrcSet().
export const cardArt = (verb: string) => `/art/verbs/${verb}-card.webp`;
export const cardSrc = (verb: string) => `/art/verbs/${verb}-card-320.webp`;
export const cardSrcSet = (verb: string) => srcSet(cardArt(verb), "card");
export const storySrcSet = (src: string) => srcSet(src, "story");

// The tiny blurred copy sits behind the image until the real one paints
// over it, so a slow image never leaves an empty box.
export function placeholder(src: string): string | undefined {
  return (placeholders as Record<string, string>)[src];
}
export function placeholderStyle(src: string) {
  const url = placeholder(src);
  return url
    ? { backgroundImage: `url("${url}")`, backgroundSize: "cover" }
    : undefined;
}
export function placeholderAttr(src: string) {
  const url = placeholder(src);
  return url
    ? ` style="background-image:url(&quot;${url}&quot;);background-size:cover"`
    : "";
}

// Starts the download while the router preloads a page on hover or touch,
// so the image is usually cached by the time the page renders.
export function warmImage(src: string, srcset?: string, sizes?: string) {
  if (typeof window === "undefined") return;
  const image = new Image();
  if (sizes) image.sizes = sizes;
  if (srcset) image.srcset = srcset;
  image.src = src;
}

// The card shown beside a docs page: a junji verb's own card, or the tool's.
export function portraitOf(topicId: string): string | undefined {
  const [tool, verb] = topicId.split("/");
  return tool === "junji" && verb && Object.hasOwn(verbs, verb)
    ? verb
    : ["junji", "yokai"].includes(topicId)
      ? topicId
      : undefined;
}
