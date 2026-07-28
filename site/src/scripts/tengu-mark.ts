type Cleanup = () => void;

function scrollRoot(): HTMLElement | null {
  const stage = document.querySelector<HTMLElement>(".site-stage__inner");
  if (!stage) return null;
  return getComputedStyle(stage).overflowY === "visible" ? null : stage;
}

export function initTenguMark(): Cleanup {
  const mark = document.querySelector<HTMLElement>("[data-tengu-mask]");
  if (!mark) return () => {};

  mark.dataset.entered = "true";

  if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
    mark.dataset.visible = "false";
    return () => {};
  }

  if (!("IntersectionObserver" in window)) {
    mark.dataset.visible = "true";
    return () => {
      mark.dataset.visible = "false";
    };
  }

  const observer = new IntersectionObserver(
    ([entry]) => {
      mark.dataset.visible = String(entry?.isIntersecting ?? false);
    },
    { root: scrollRoot(), threshold: 0.12 },
  );
  observer.observe(mark);

  return () => {
    observer.disconnect();
    mark.dataset.visible = "false";
  };
}
