import { useEffect, type RefObject } from "react";

// Blocks marked data-reveal rise and fade in once as they scroll into view.
// Only blocks that start wholly below the viewport are hidden, and only from
// an IntersectionObserver callback, so nothing already on screen disappears
// and no layout is read during hydration. Without JavaScript nothing is armed.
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
          // innerHeight is the real viewport; the root margin below is not.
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
      // Blocks that arrive together follow one another down the page.
      arriving
        .sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top)
        .forEach(({ target }, order) => {
          const block = target as HTMLElement;
          const step = String(Math.min(order, 3));
          block.style.setProperty("--reveal-order", step);
          block.dataset.reveal = "shown";
          // Drop the animation once it is over, so hover and focus styles
          // of the block and its children are not held by animation fills.
          const timer = window.setTimeout(() => {
            timers.delete(timer);
            block.dataset.reveal = "";
            block.style.removeProperty("--reveal-order");
          }, 1200);
          timers.add(timer);
        });
    },
    { rootMargin: "0px 0px -6% 0px" },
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
