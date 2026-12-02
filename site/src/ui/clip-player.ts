import { toggleIcons } from "../lib/clips";

// Behaviour for a <figure class="clip"> (see lib/clips.ts and DESIGN.md › Media): loop while at
// least half of it is in view, pause off screen and in background tabs, and keep a visible
// Play/Pause button. Under reduced motion or Save-Data nothing plays until the reader asks.
export function playClip(figure: HTMLElement) {
  const video = figure.querySelector("video"),
    button = figure.querySelector<HTMLButtonElement>(".clip-toggle");
  if (!video || !button) return () => {};
  const caption = figure.querySelector("figcaption > span")?.textContent ?? "";
  const still =
    matchMedia("(prefers-reduced-motion: reduce)").matches ||
    Boolean(
      (navigator as Navigator & { connection?: { saveData?: boolean } })
        .connection?.saveData,
    );
  let wanted = !still,
    visible = false;
  const label = () => {
    const word = wanted ? figure.dataset.pause! : figure.dataset.play!;
    button.querySelector("span")!.textContent = word;
    button.querySelector("path")!.setAttribute("d", toggleIcons[wanted ? "pause" : "play"]);
    button.setAttribute("aria-label", word + ": " + caption);
  };
  const sync = () => {
    if (wanted && visible && !document.hidden) {
      video.play().catch((error: DOMException) => {
        // A pause before playback starts rejects with AbortError; only a refusal stops it.
        if (error.name !== "NotAllowedError") return;
        wanted = false;
        label();
      });
    } else if (!video.paused) video.pause();
  };
  const observer = new IntersectionObserver(
    ([entry]) => {
      visible = entry.isIntersecting;
      sync();
    },
    { threshold: 0.5 },
  );
  const toggle = () => {
    wanted = !wanted;
    label();
    sync();
  };
  observer.observe(video);
  document.addEventListener("visibilitychange", sync);
  button.addEventListener("click", toggle);
  button.hidden = false;
  label();
  return () => {
    observer.disconnect();
    document.removeEventListener("visibilitychange", sync);
    button.removeEventListener("click", toggle);
    video.pause();
  };
}

// Enhance every clip inside a container whose HTML came from Markdown.
export function playClips(root: HTMLElement) {
  const stops = [...root.querySelectorAll<HTMLElement>("figure.clip")].map(
    playClip,
  );
  return () => stops.forEach((stop) => stop());
}
