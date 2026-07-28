/**
 * koi homepage scroll narrative — scroll-linked koi chase, composition assembly,
 * workflow path sync via IntersectionObserver, and Astro view-transition cleanup.
 */

type Cleanup = () => void;

function stageScrollRoot(): HTMLElement | null {
  const stage = document.querySelector<HTMLElement>(".site-stage__inner");
  if (!stage) return null;
  return getComputedStyle(stage).overflowY === "visible" ? null : stage;
}

function prefersReducedMotion(): boolean {
  return matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function initKoiPond(): Cleanup {
  const pond = document.querySelector<HTMLElement>("[data-koi]");
  if (!pond) return () => {};

  const reduced = prefersReducedMotion();
  pond.dataset.koiState = reduced ? "settled" : "scroll";

  if (reduced) {
    return () => {};
  }

  const stage = document.querySelector<HTMLElement>(".site-stage__inner");
  let frame = 0;

  const render = () => {
    frame = 0;
    const root = stageScrollRoot();
    const scrollTop = root?.scrollTop ?? window.scrollY;
    const viewport = root?.clientHeight ?? window.innerHeight;
    const pixelsPerTurn = Math.max(640, viewport * 1.15);
    pond.style.setProperty("--koi-scroll-turn", `${scrollTop / pixelsPerTurn}turn`);
  };

  const schedule = () => {
    if (frame) return;
    frame = window.requestAnimationFrame(render);
  };

  stage?.addEventListener("scroll", schedule, { passive: true });
  window.addEventListener("scroll", schedule, { passive: true });
  window.addEventListener("resize", schedule, { passive: true });
  render();

  return () => {
    stage?.removeEventListener("scroll", schedule);
    window.removeEventListener("scroll", schedule);
    window.removeEventListener("resize", schedule);
    if (frame) window.cancelAnimationFrame(frame);
    pond.style.removeProperty("--koi-scroll-turn");
  };
}

function initCompositionAssembly(): Cleanup {
  const root = document.querySelector<HTMLElement>("[data-koi-composition]");
  if (!root) return () => {};

  root.dataset.storyReady = "true";
  const nodes = Array.from(root.querySelectorAll<HTMLElement>("[data-compose-node]"));
  const links = Array.from(root.querySelectorAll<HTMLElement>("[data-compose-link]"));
  const ledger = root.querySelector<HTMLElement>(".koi-composition__ledger");
  const timers: number[] = [];
  const later = (fn: () => void, ms: number) => {
    timers.push(window.setTimeout(fn, ms));
  };

  const assemble = () => {
    nodes.forEach((node) => {
      node.dataset.assembled = "true";
    });
    links.forEach((link) => {
      link.dataset.lit = "true";
    });
    if (ledger) ledger.dataset.assembled = "true";
  };

  if (prefersReducedMotion() || !("IntersectionObserver" in window)) {
    assemble();
    return () => {};
  }

  let assembled = false;
  let observer: IntersectionObserver | null = null;

  observer = new IntersectionObserver(
    (entries) => {
      if (assembled) return;
      if (!entries.some((entry) => entry.isIntersecting)) return;
      assembled = true;

      nodes.forEach((node, index) => {
        later(() => {
          node.dataset.assembled = "true";
        }, index * 110);
      });

      links.forEach((link, index) => {
        later(() => {
          link.dataset.lit = "true";
        }, 280 + index * 160);
      });

      later(() => {
        if (ledger) ledger.dataset.assembled = "true";
      }, 280 + links.length * 160 + 120);

      observer?.disconnect();
    },
    { root: stageScrollRoot(), threshold: 0.22 },
  );

  observer.observe(root);

  return () => {
    observer?.disconnect();
    timers.forEach((timer) => window.clearTimeout(timer));
    delete root.dataset.storyReady;
  };
}

function initWorkflowStories(): Cleanup {
  const layouts = Array.from(
    document.querySelectorAll<HTMLElement>(".koi-workflows__layout"),
  );
  if (!layouts.length) return () => {};

  const observers: IntersectionObserver[] = [];
  const cleanups: Cleanup[] = [];

  layouts.forEach((layout) => {
    const steps = Array.from(layout.querySelectorAll<HTMLElement>("[data-story-step]"));
    const scenes = Array.from(layout.querySelectorAll<HTMLElement>("[data-story-scene]"));
    if (!steps.length || steps.length !== scenes.length) return;

    const pathTimers = new Map<HTMLElement, number>();

    const lightPath = (scene: HTMLElement) => {
      const pathNodes = Array.from(scene.querySelectorAll<HTMLElement>("[data-path-node]"));
      pathNodes.forEach((node) => {
        node.dataset.lit = "false";
      });
      pathNodes.forEach((node, nodeIndex) => {
        const existing = pathTimers.get(node);
        if (existing !== undefined) window.clearTimeout(existing);
        const id = window.setTimeout(() => {
          node.dataset.lit = "true";
          pathTimers.delete(node);
        }, nodeIndex * 100);
        pathTimers.set(node, id);
      });
    };

    const activate = (index: number) => {
      scenes.forEach((scene, sceneIndex) => {
        scene.dataset.active = String(sceneIndex === index);
        if (sceneIndex === index) lightPath(scene);
      });
      steps.forEach((step, stepIndex) => {
        step.dataset.active = String(stepIndex === index);
      });
    };

    activate(0);

    if (
      prefersReducedMotion() ||
      matchMedia("(max-width: 820px)").matches ||
      !("IntersectionObserver" in window)
    ) {
      scenes.forEach((scene) => {
        scene.querySelectorAll<HTMLElement>("[data-path-node]").forEach((node) => {
          node.dataset.lit = "true";
        });
      });
      return;
    }

    const visibility = new Map<Element, number>();
    const storyObserver = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => visibility.set(entry.target, entry.intersectionRatio));
        let activeIndex = 0;
        let activeRatio = 0;
        steps.forEach((step, index) => {
          const ratio = visibility.get(step) ?? 0;
          if (ratio > activeRatio) {
            activeIndex = index;
            activeRatio = ratio;
          }
        });
        if (activeRatio > 0) activate(activeIndex);
      },
      {
        root: stageScrollRoot(),
        threshold: [0, 0.15, 0.3, 0.45, 0.6, 0.75, 0.9],
      },
    );

    steps.forEach((step) => storyObserver.observe(step));
    observers.push(storyObserver);

    cleanups.push(() => {
      storyObserver.disconnect();
      pathTimers.forEach((id) => window.clearTimeout(id));
      pathTimers.clear();
    });
  });

  return () => {
    observers.forEach((observer) => observer.disconnect());
    cleanups.forEach((fn) => fn());
  };
}

let activeCleanup: Cleanup | null = null;

export function initKoiStory(): Cleanup {
  activeCleanup?.();
  const stops = [initKoiPond(), initCompositionAssembly(), initWorkflowStories()];
  let stopped = false;
  const cleanup = () => {
    if (stopped) return;
    stopped = true;
    stops.forEach((stop) => stop());
    if (activeCleanup === cleanup) activeCleanup = null;
  };
  activeCleanup = cleanup;
  return cleanup;
}
