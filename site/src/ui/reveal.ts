import { animate, inView } from "motion";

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
  beat = 0.08;

export function revealOnScroll(page: HTMLElement) {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return () => {};
  const fold = innerHeight * 0.92;
  const waiting = [...page.querySelectorAll<HTMLElement>(blocks)].filter(
    (block) => block.getBoundingClientRect().top > fold,
  );
  for (const block of waiting) {
    block.style.opacity = "0";
    block.style.transform = `translateY(${rise}px)`;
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
      animate(
        block,
        {
          opacity: [0, 1],
          transform: [`translateY(${rise}px)`, "translateY(0px)"],
        },
        { duration: 0.9, delay: index * beat, ease: [0.23, 1, 0.32, 1] },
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
  };
}
