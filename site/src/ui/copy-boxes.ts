import { useEffect } from "react";

// Wires the copy boxes inside Markdown rendered with dangerouslySetInnerHTML
// (lib/install.ts writes them). Without JavaScript the button stays hidden and
// the text is still there to select.
export function wireCopyBoxes(root: HTMLElement) {
  const done = new AbortController();
  const timers = new Set<ReturnType<typeof setTimeout>>();
  for (const box of root.querySelectorAll<HTMLElement>("[data-copy]")) {
    const button = box.querySelector("button"),
      label = button?.querySelector("span"),
      text = box.querySelector("code")?.textContent;
    if (!button || !label || !text) continue;
    const idle = label.textContent;
    button.hidden = false;
    button.addEventListener(
      "click",
      async () => {
        box.querySelector(":scope > p")?.remove();
        try {
          await navigator.clipboard.writeText(text);
          label.textContent = box.dataset.copied ?? idle;
          timers.add(setTimeout(() => (label.textContent = idle), 2400));
        } catch {
          const note = document.createElement("p");
          note.setAttribute("role", "status");
          note.textContent = box.dataset.fail ?? "";
          box.append(note);
        }
      },
      { signal: done.signal },
    );
  }
  return () => {
    done.abort();
    timers.forEach(clearTimeout);
  };
}

export function useCopyBoxes(
  root: React.RefObject<HTMLElement | null>,
  html: string,
) {
  useEffect(() => wireCopyBoxes(root.current!), [root, html]);
}
