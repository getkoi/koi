import { useEffect, type RefObject } from "react";

// Blocks marked data-reveal rise and fade in once as they scroll into view.
// Only blocks that start wholly below the viewport are hidden, and only from
// an IntersectionObserver callback, so nothing already on screen disappears
// and no layout is read during hydration. Without JavaScript nothing is armed.
//
// The observer looks ahead of the viewport (a positive bottom margin), so the
// entrance starts while the block is still below the fold and is over, or
// nearly, when it comes into view. Safari delivers observer callbacks late
// during momentum scrolling; waiting until a block was already inside the
// viewport made content appear long after it arrived.
const lookAhead = "0px 0px 15% 0px";
export function revealOnScroll(root: HTMLElement) {
  const blocks = root.querySelectorAll<HTMLElement>("[data-reveal]");
  if (!blocks.length || typeof IntersectionObserver !== "function")
    return () => {};
  const timers = new Set<number>();
  const seen = new WeakSet<Element>();
  const observer = new IntersectionObserver(
    (entries) => {
      const arriving: IntersectionObserverEntry[] = [];
      for (const entry of entries) {
        const block = entry.target as HTMLElement;
        const first = !seen.has(block);
        seen.add(block);
        if (first) {
          // Arm only blocks that are outside the observed area (viewport plus
          // look-ahead) and below the real viewport (innerHeight, not the
          // margin). A block already inside the look-ahead stays as it is:
          // the observer will not call again until it leaves, so arming it
          // would leave it hidden.
          const below = entry.boundingClientRect.top >= innerHeight;
          if (!entry.isIntersecting && below) block.dataset.reveal = "armed";
          else observer.unobserve(block);
          continue;
        }
        if (entry.isIntersecting) {
          observer.unobserve(block);
          arriving.push(entry);
        }
      }
      // Blocks that arrive together follow one another down the page, by one
      // step at most, so nothing waits behind a long queue.
      arriving
        .sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top)
        .forEach(({ target }, order) => {
          const block = target as HTMLElement;
          const step = String(Math.min(order, 1));
          block.style.setProperty("--reveal-order", step);
          block.dataset.reveal = "shown";
          // Drop the animation once it is over, so hover and focus styles
          // of the block and its children are not held by animation fills.
          const timer = window.setTimeout(() => {
            timers.delete(timer);
            block.dataset.reveal = "";
            block.style.removeProperty("--reveal-order");
          }, 700);
          timers.add(timer);
        });
    },
    { rootMargin: lookAhead },
  );
  blocks.forEach((block) => observer.observe(block));
  return () => {
    observer.disconnect();
    timers.forEach((timer) => window.clearTimeout(timer));
    blocks.forEach((block) => {
      if (block.dataset.reveal) block.dataset.reveal = "";
    });
  };
}

export function useReveal(root: RefObject<HTMLElement | null>) {
  useEffect(() => {
    if (root.current) return revealOnScroll(root.current);
  }, [root]);
}
