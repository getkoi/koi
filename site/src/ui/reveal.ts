// The mini animate drives the browser's own animation engine and nothing
// else: a tenth of the full one, which also carries springs and value
// animation this page never uses.
import { animate } from "motion/mini";
import { inView } from "motion";

// Scroll entrances for the landing: each block below the fold rises into
// place as it comes into view, neighbours a beat apart. Only blocks that are
// still off screen when this runs are hidden, so nothing the reader can
// already see ever blinks, and without script or under reduced motion the
// page is simply all there. Opacity and transform only, handed to the
// browser's own animation engine.

const blocks = [
  ".river-copy",
  ".demo",
  ".gains-intro",
  ".gains-list.reading-glass > div",
  ".own-ai-proof",
  ".tool-index",
  ".story-teaser",
].join(",");

const rise = 28,
  beat = 0.08,
  strong = [0.23, 1, 0.32, 1] as const;

// A section title enters word by word. Its words are wrapped only while the
// title waits off screen and plays; afterwards it is plain text again.
function wordsOf(block: HTMLElement) {
  const title = block.querySelector<HTMLElement>("h2");
  if (!title || title.childElementCount) return;
  const text = title.textContent ?? "";
  const words = text.split(/\s+/).filter(Boolean);
  title.setAttribute("aria-label", text);
  title.textContent = "";
  const spans = words.map((word, index) => {
    const span = document.createElement("span");
    span.textContent = word;
    span.setAttribute("aria-hidden", "true");
    span.style.cssText = "display:inline-block;opacity:0";
    title.append(span, index < words.length - 1 ? " " : "");
    return span;
  });
  const restore = () => {
    title.textContent = text;
    title.removeAttribute("aria-label");
  };
  return { spans, restore };
}

export function revealOnScroll(page: HTMLElement) {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return () => {};
  const fold = innerHeight * 0.92;
  const waiting = [...page.querySelectorAll<HTMLElement>(blocks)].filter(
    (block) => block.getBoundingClientRect().top > fold,
  );
  const titles = new Map<HTMLElement, NonNullable<ReturnType<typeof wordsOf>>>();
  for (const block of waiting) {
    block.style.opacity = "0";
    block.style.transform = `translateY(${rise}px)`;
    const title = wordsOf(block);
    if (title) titles.set(block, title);
  }
  // Blocks that cross the line in the same frame enter in reading order.
  let batch: HTMLElement[] = [],
    frame = 0;
  const enter = () => {
    frame = 0;
    const order = batch.sort(
      (a, b) =>
        a.getBoundingClientRect().top - b.getBoundingClientRect().top ||
        a.getBoundingClientRect().left - b.getBoundingClientRect().left,
    );
    batch = [];
    order.forEach((block, index) => {
      const title = titles.get(block);
      title?.spans.forEach((span, word) => {
        const last = word === title.spans.length - 1;
        animate(
          span,
          {
            opacity: [0, 1],
            transform: ["translateY(0.45em)", "translateY(0em)"],
          },
          {
            duration: 0.8,
            delay: index * beat + 0.12 + word * 0.055,
            ease: strong,
          },
        ).then(() => {
          if (last) setTimeout(title.restore);
        });
      });
      animate(
        block,
        {
          opacity: [0, 1],
          transform: [`translateY(${rise}px)`, "translateY(0px)"],
        },
        { duration: 0.9, delay: index * beat, ease: strong },
      ).then(() =>
        // After Motion has written the final values: leave no inline style,
        // so the block is back to plain flow.
        setTimeout(() => {
          block.style.opacity = "";
          block.style.transform = "";
        }),
      );
    });
  };
  const stops = waiting.map((block) =>
    inView(
      block,
      () => {
        batch.push(block);
        frame ||= requestAnimationFrame(enter);
      },
      // The block's top edge is a little way into the screen: the entrance
      // plays where the eye already is, not at the very edge.
      { margin: "0px 0px -8% 0px" },
    ),
  );
  return () => {
    cancelAnimationFrame(frame);
    for (const stop of stops) stop();
    for (const block of waiting) {
      block.style.opacity = "";
      block.style.transform = "";
    }
    for (const title of titles.values()) title.restore();
  };
}
