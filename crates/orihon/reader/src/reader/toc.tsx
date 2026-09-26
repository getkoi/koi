import { useEffect, useRef, useState } from "react";

export type OutlineItem = {
  id: string;
  title: string;
  kind: string;
};

export function CourseMap({ items }: { items: OutlineItem[] }) {
  const [current, setCurrent] = useState(items[0]?.id ?? "");
  const body = useRef<HTMLDivElement>(null);
  const spine = useRef<HTMLDivElement>(null);
  const tick = useRef<HTMLDivElement>(null);
  const reduce = useRef(
    typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches,
  );

  const currentIndex = Math.max(0, items.findIndex((item) => item.id === current));
  const currentTitle = items[currentIndex]?.title ?? "";

  const placeTick = () => {
    const currentLink = body.current?.querySelector<HTMLElement>("a[aria-current='true']");
    if (!currentLink || !spine.current || !tick.current || !body.current) return;
    const li = currentLink.closest("li");
    if (!li) return;
    const spineBox = spine.current.getBoundingClientRect();
    const liBox = li.getBoundingClientRect();
    const y = liBox.top - spineBox.top + liBox.height / 2 - tick.current.offsetHeight / 2;
    body.current.style.setProperty("--toc-tick-y", `${Math.max(0, y)}px`);
    const track = spineBox.height - 16;
    const progress = track <= 0 ? 0 : Math.min(1, Math.max(0, (y + tick.current.offsetHeight / 2 - 8) / track));
    body.current.style.setProperty("--toc-progress", progress.toFixed(4));
  };

  const move = (id: string, morph = false) => {
    if (!id || id === current) {
      placeTick();
      return;
    }
    const run = () => setCurrent(id);
    if (morph && !reduce.current && typeof document.startViewTransition === "function") {
      document.startViewTransition(run);
    } else {
      run();
    }
  };

  useEffect(() => {
    placeTick();
  }, [current, items]);

  useEffect(() => {
    if (items.length === 0 || typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver(
      (entries) => {
        const visible = entries
          .filter((entry) => entry.isIntersecting)
          .sort((left, right) => left.boundingClientRect.top - right.boundingClientRect.top);
        const id = visible[0]?.target.id;
        if (id) move(id);
      },
      { rootMargin: "0px 0px -65% 0px", threshold: 0.08 },
    );
    for (const item of items) {
      const el = document.getElementById(item.id);
      if (el) observer.observe(el);
    }
    return () => observer.disconnect();
  }, [items]);

  useEffect(() => {
    let frame = 0;
    const onFrame = () => {
      frame = 0;
      placeTick();
    };
    const onScroll = () => {
      if (frame) return;
      frame = requestAnimationFrame(onFrame);
    };
    window.addEventListener("scroll", onScroll, { passive: true });
    window.addEventListener("resize", onFrame);
    return () => {
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onFrame);
    };
  }, [current, items]);

  if (items.length === 0) return null;

  return (
    <nav className="toc" aria-labelledby="toc-title">
      <details
        open
        onToggle={() => {
          requestAnimationFrame(placeTick);
        }}
      >
        <summary>
          <span className="toc-label" id="toc-title">
            On this page
          </span>
          <span className="toc-meta">
            <span className="toc-count">
              {currentIndex + 1} / {items.length}
            </span>
            <span className="toc-chevron" aria-hidden="true" />
          </span>
          <span className="toc-here">{currentTitle}</span>
        </summary>
        <div className="toc-body" ref={body}>
          <div className="toc-spine" ref={spine} aria-hidden="true">
            <div className="toc-spine-track" />
            <div className="toc-spine-fill" />
            <div className="toc-tick" ref={tick} />
          </div>
          <ol>
            {items.map((item, index) => (
              <li key={item.id}>
                <a
                  href={`#${item.id}`}
                  aria-current={item.id === current ? "true" : undefined}
                  onClick={() => move(item.id, true)}
                >
                  <span className="toc-n" aria-hidden="true">
                    {String(index + 1).padStart(2, "0")}
                  </span>
                  <span className="toc-name">{item.title}</span>
                  <span className="toc-kind">{item.kind}</span>
                </a>
              </li>
            ))}
          </ol>
        </div>
      </details>
    </nav>
  );
}
