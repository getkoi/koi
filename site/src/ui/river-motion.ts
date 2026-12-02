import { createKoiRenderer } from "./koi-skin";
import { createWake } from "./koi-wake";
import {
  planSwim,
  skullAxis,
  type Fish,
  type Place,
  type Pool,
} from "./swim-path";

export function ripple(page: HTMLElement, x: number, y: number) {
  const bounds = page.getBoundingClientRect();
  const mark = document.createElement("i");
  mark.className = "water-ring";
  mark.setAttribute("aria-hidden", "true");
  mark.style.left = x - bounds.left + "px";
  mark.style.top = y - bounds.top + "px";
  const existing = page.querySelectorAll(".water-ring");
  if (existing.length >= 3) existing[0].remove();
  page.appendChild(mark);
  const wave = mark.animate(
    [
      { transform: "scale(.16)", opacity: 0.52 },
      { transform: "scale(1.15)", opacity: 0 },
    ],
    { duration: 2050, easing: "cubic-bezier(.2,.58,.34,1)" },
  );
  wave.onfinish = () => mark.remove();
  for (const el of page.querySelectorAll<HTMLElement>(".koi-response")) {
    const rect = el.getBoundingClientRect(),
      dx = rect.left + rect.width / 2 - x,
      dy = rect.top + rect.height / 2 - y;
    const fish = el.closest<HTMLElement>("[data-fish]")!;
    const reach = fish.offsetWidth * 0.9;
    const proximity = 1 - Math.hypot(dx, dy) / Math.max(1, reach);
    if (proximity <= 0 || el.getAnimations().length) continue;
    el.dispatchEvent(
      new CustomEvent("koi-kick", { bubbles: true, detail: proximity }),
    );
    const species = fish.dataset.fish as Fish;
    const direction = species === "sumi" ? -1 : 1;
    const heading = new DOMMatrixReadOnly(getComputedStyle(fish).transform);
    const side = (heading.a * dy - heading.b * dx) / reach;
    // Sumi's engraved snout points up and left. Carry the kick along the
    // actual skull axis, then ease the extra speed back into the live course.
    const axis = skullAxis[species];
    const advance = el.offsetWidth * 0.11 * proximity;
    const push = `translate(${Math.cos(axis) * advance}px, ${Math.sin(axis) * advance}px)`;
    el.animate(
      [
        { transform: "translate(0, 0) rotate(0deg)", easing: "ease-in-out" },
        {
          transform: `${push} rotate(${direction * side * proximity * 2.4}deg)`,
          offset: 0.31,
          easing: "ease-in-out",
        },
        { transform: "translate(0, 0) rotate(0deg)" },
      ],
      { duration: 3500 },
    );
  }
}

export function swimCurrent(page: HTMLElement) {
  // A visit has its own waterway. Reflowing the paper keeps its bends in place.
  const seed = Math.floor(Math.random() * 0x100000000);
  const fish = Array.from(page.querySelectorAll<HTMLElement>(".river-fish"));
  const spaces = Array.from(page.querySelectorAll<HTMLElement>("[data-water]"));
  const listeners = new AbortController();
  let schools: { duration: number; animation: Animation }[] = [];
  let renderer: ReturnType<typeof createKoiRenderer> | undefined;
  let water: ReturnType<typeof createWake> | undefined;
  let enabled = false,
    started = false,
    pending = 0,
    measured = "";
  const running = () => enabled && !document.hidden;

  function playback() {
    page.dataset.flow = running() ? "running" : "paused";
    renderer?.setRunning(running());
    for (const { animation } of schools) {
      if (running()) animation.play();
      else animation.pause();
    }
    if (!running()) {
      water?.clear();
      page.querySelectorAll(".water-ring").forEach((mark) => mark.remove());
      page
        .querySelectorAll(".koi-response")
        .forEach((el) => el.getAnimations().forEach((a) => a.cancel()));
    }
  }

  function measure() {
    pending = 0;
    const bounds = page.getBoundingClientRect();
    const pools = Object.fromEntries(
      spaces.map((el) => {
        const r = el.getBoundingClientRect();
        return [
          el.dataset.water,
          {
            x: r.left - bounds.left + r.width / 2,
            y: r.top - bounds.top + r.height / 2,
            width: r.width,
            height: r.height,
          },
        ];
      }),
    ) as Record<Place, Pool>;
    const sizes = fish.map((el) => [el.offsetWidth, el.offsetHeight]);
    if (!bounds.width || sizes.some(([width, height]) => !width || !height))
      return;
    const geometry = JSON.stringify([pools, bounds.width, sizes]);
    if (geometry === measured) return;
    measured = geometry;
    schools = fish.map((el, index) => {
      const old = schools[index],
        elapsed = Number(old?.animation.currentTime ?? 0);
      const progress = old ? (elapsed % old.duration) / old.duration : 0;
      const plan = planSwim(
        el.dataset.fish as Fish,
        pools,
        bounds.width,
        sizes[index][0],
        sizes[index][1],
        seed,
        { seconds: renderer?.elapsedSeconds() ?? 0, progress },
      );
      old?.animation.cancel();
      const animation = el.animate(plan.travel, {
        duration: plan.duration,
        iterations: Infinity,
        easing: "linear",
        fill: "both",
      });
      animation.pause();
      animation.currentTime = progress * plan.duration;
      renderer?.setCourse(
        el.dataset.fish as Fish,
        plan.duration,
        progress * plan.duration,
        plan.turns,
        plan.spineAngles,
      );
      return { duration: plan.duration, animation };
    });
    playback();
  }
  const resize = new ResizeObserver(() => {
    if (!pending) pending = requestAnimationFrame(measure);
  });

  function start() {
    started = true;
    water = createWake(page);
    renderer = createKoiRenderer(fish, water.release, seed);
    page.addEventListener(
      "koi-kick",
      (event) => {
        const actor = (event.target as Element).closest<HTMLElement>(
          "[data-fish]",
        );
        if (actor && running())
          renderer?.kick(
            actor.dataset.fish as Fish,
            (event as CustomEvent<number>).detail,
          );
      },
      { signal: listeners.signal },
    );
    measure();
    [page, ...spaces].forEach((el) => resize.observe(el));
  }
  const splash = (event: MouseEvent) => {
    if (
      !running() ||
      !(event.target instanceof Element) ||
      event.target.closest(
        "a,button,input,select,textarea,summary,.demo,.tool-index,.specimen,.river-copy,.cover-copy,.story-teaser",
      ) ||
      window.getSelection()?.toString()
    )
      return;
    ripple(page, event.clientX, event.clientY);
  };
  page.addEventListener("click", splash, { signal: listeners.signal });
  document.addEventListener("visibilitychange", playback, {
    signal: listeners.signal,
  });
  return {
    setSwimming(value: boolean) {
      enabled = value;
      if (value && !started) start();
      else playback();
    },
    dispose() {
      enabled = false;
      playback();
      renderer?.dispose();
      water?.dispose();
      schools.forEach(({ animation }) => animation.cancel());
      cancelAnimationFrame(pending);
      resize.disconnect();
      listeners.abort();
    },
  };
}
