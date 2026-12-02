import { useEffect, useId, useState, useSyncExternalStore } from "react";
import type { Language } from "../lib/site";

export type Section = { id: string; text: string };

const wide = "(min-width: 74rem)";
function watchWidth(notify: () => void) {
  const media = window.matchMedia(wide);
  media.addEventListener("change", notify);
  return () => media.removeEventListener("change", notify);
}

export function ArticleContents({
  sections,
  lang,
}: {
  sections: Section[];
  lang: Language;
}) {
  const label = lang === "pt" ? "Seções" : "Sections";
  const labelId = useId(),
    listId = useId();
  const desktop = useSyncExternalStore(
    watchWidth,
    () => matchMedia(wide).matches,
    () => false,
  );
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState("");
  useEffect(() => {
    const headings = sections
      .map(({ id }) => document.getElementById(id))
      .filter((el): el is HTMLElement => el !== null);
    if (!headings.length) return;
    let frame = 0;
    let top = 0;
    const update = () => {
      frame = 0;
      let low = 0,
        high = headings.length;
      while (low < high) {
        const mid = (low + high) >>> 1;
        if (headings[mid].getBoundingClientRect().top <= top + 2) low = mid + 1;
        else high = mid;
      }
      setActive(headings[low - 1]?.id ?? "");
    };
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(update);
    };
    const measure = () => {
      top =
        parseFloat(
          getComputedStyle(document.documentElement).scrollPaddingTop,
        ) || 0;
      schedule();
    };
    const observer = new ResizeObserver(measure);
    observer.observe(document.body);
    measure();
    window.addEventListener("scroll", schedule, { passive: true });
    window.addEventListener("resize", measure);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
      window.removeEventListener("scroll", schedule);
      window.removeEventListener("resize", measure);
    };
  }, [sections]);
  return (
    <nav
      className="article-contents"
      aria-labelledby={labelId}
      data-open={open}
    >
      <h2 id={labelId}>
        {desktop ? (
          label
        ) : (
          <button
            type="button"
            aria-expanded={open}
            aria-controls={listId}
            onClick={() => setOpen(!open)}
          >
            {label}
            <span aria-hidden="true">⌄</span>
          </button>
        )}
      </h2>
      <ul id={listId}>
        {sections.map(({ id, text }) => (
          <li key={id}>
            <a
              href={"#" + id}
              aria-current={active === id ? "location" : undefined}
              onClick={() => setOpen(false)}
            >
              {text}
            </a>
          </li>
        ))}
      </ul>
      <noscript>
        <style>
          {
            ".article-contents[data-open] ul{display:block}.article-contents h2 span{display:none}"
          }
        </style>
      </noscript>
    </nav>
  );
}
