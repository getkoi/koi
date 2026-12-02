import { createKoiRenderer } from "./koi-skin";
import { createWake } from "./koi-wake";
import { nextIdle, whenSettled } from "./idle";
import { leadDuration, leadEasing, leadFrames, leadOffset } from "./swim-lead";
import {
  pivot,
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
    const heading = shownPose(fish) ?? new DOMMatrixReadOnly();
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

// Dissolve a ring from wherever it is instead of removing it mid-frame.
function fadeRing(mark: HTMLElement) {
  if (mark.dataset.fading) return;
  mark.dataset.fading = "";
  const { opacity, transform } = getComputedStyle(mark);
  mark.getAnimations().forEach((wave) => wave.cancel());
  mark.animate(
    [
      { opacity, transform },
      { opacity: 0, transform },
    ],
    {
      duration: 600,
      easing: "cubic-bezier(.4, 0, .2, 1)",
      fill: "forwards",
    },
  ).onfinish = () => mark.remove();
}

// The transform on screen now: the printed still's pose before any course,
// otherwise the course and any lead-in still easing on top of it.
function shownPose(el: HTMLElement) {
  const course = transformOf(el),
    lead = transformOf(leadLayer(el));
  return course && lead ? course.multiply(lead) : course;
}

function transformOf(el: Element | null) {
  const transform = el ? getComputedStyle(el).transform : "none";
  try {
    return new DOMMatrixReadOnly(transform === "none" ? undefined : transform);
  } catch {
    return undefined;
  }
}

// The layer inside the fish that carries the lead-in. It has the fish's box
// and transform origin, so its transform composes after the course, in the
// fish's own frame: the pose on screen is course · lead.
function leadLayer(el: HTMLElement) {
  return el.querySelector<HTMLElement>(".koi-lead");
}

type Layout = { x: number; y: number; width: number };

// Where the fish turns about, in page coordinates (the centre of its pool,
// where the fish is centred, moved to the engraved pivot), and its width.
function layoutOf(el: HTMLElement, bounds: DOMRect): Layout {
  const pool = el.closest<HTMLElement>("[data-water]")!.getBoundingClientRect();
  const at = pivot[el.dataset.fish as Fish];
  const width = el.offsetWidth;
  return {
    x: pool.left - bounds.left + pool.width / 2 + (at.x - 0.5) * width,
    y: pool.top - bounds.top + pool.height / 2 + (at.y - 0.5) * el.offsetHeight,
    width,
  };
}

// The course rarely continues exactly where the fish is on screen: the still
// is printed elsewhere, a reflow charts a new course, moves the pool or
// resizes the fish. Put the difference on the lead layer and ease it away,
// so the fish drifts from the pose the reader saw into the current instead
// of jumping there. The travel and the lead-in each replace the transform
// of their own element. Never `composite: "add"` a second animation onto
// the fish: that sends every transform animation on it to the main thread,
// where hydration, scrolling or video decoding make it stutter. The lead-in
// starts paused; playback() lets it run with the travel. Cancel any earlier
// lead-in first, so `course` is the travel alone.
function leadIn(
  el: HTMLElement,
  shown: DOMMatrixReadOnly | undefined,
  from?: Layout,
  to?: Layout,
) {
  const layer = leadLayer(el);
  const course = transformOf(el);
  const reflow = from && to && to.width;
  const offset =
    shown &&
    course &&
    leadOffset(
      shown,
      course,
      reflow ? { x: from.x - to.x, y: from.y - to.y } : undefined,
      reflow ? from.width / to.width : 1,
    );
  if (!offset || !layer) return undefined;
  const lead = layer.animate(leadFrames(offset), {
    duration: leadDuration(
      offset,
      Math.hypot(el.offsetWidth, el.offsetHeight) / 2,
    ),
    easing: leadEasing,
  });
  lead.pause();
  return lead;
}

export function swimCurrent(page: HTMLElement) {
  // A visit has its own waterway. Reflowing the paper keeps its bends in place.
  const seed = Math.floor(Math.random() * 0x100000000);
  const fish = Array.from(page.querySelectorAll<HTMLElement>(".river-fish"));
  const spaces = Array.from(page.querySelectorAll<HTMLElement>("[data-water]"));
  const listeners = new AbortController();
  const schools: {
    duration: number;
    animation: Animation;
    lead?: Animation;
    // The layout the fish's transform was last laid against.
    layout: Layout;
  }[] = [];
  let renderer: ReturnType<typeof createKoiRenderer> | undefined;
  let water: ReturnType<typeof createWake> | undefined;
  let enabled = false,
    started = false,
    // The first drawn frames are on screen (or the stills stay).
    settled = false,
    // Some part of the pond is in the viewport.
    inView = true,
    disposed = false,
    pending = 0,
    generation = 0,
    settleTimer = 0,
    measured = "";
  let cancelStart: (() => void) | undefined;
  const running = () => enabled && settled && inView && !document.hidden;

  function playback() {
    const live = running();
    page.dataset.flow = live ? "running" : "paused";
    renderer?.setRunning(live);
    for (const school of schools) {
      if (!school) continue;
      if (live) school.animation.play();
      else school.animation.pause();
      if (school.lead?.playState === "finished") school.lead = undefined;
      if (live) school.lead?.play();
      else school.lead?.pause();
    }
    // A kick holds its pose while the pond rests and resumes with it.
    for (const el of page.querySelectorAll(".koi-response"))
      for (const kick of el.getAnimations())
        if (!live) kick.pause();
        else if (kick.playState === "paused") kick.play();
    if (!live) {
      water?.fade();
      page
        .querySelectorAll<HTMLElement>(".water-ring")
        .forEach((mark) => fadeRing(mark));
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
    const run = ++generation;
    // Plan one fish per task: a whole waterway is tens of milliseconds of
    // arithmetic on a slow phone.
    void (async () => {
      for (const [index, el] of fish.entries()) {
        if (index) await nextIdle();
        if (run !== generation || disposed) return;
        schools[index] = chart(el, index, pools, bounds.width, sizes[index]);
        playback();
      }
    })();
  }
  function chart(
    el: HTMLElement,
    index: number,
    pools: Record<Place, Pool>,
    pageWidth: number,
    [width, height]: number[],
  ) {
    const old = schools[index],
      elapsed = Number(old?.animation.currentTime ?? 0);
    const progress = old ? (elapsed % old.duration) / old.duration : 0;
    const plan = planSwim(
      el.dataset.fish as Fish,
      pools,
      pageWidth,
      width,
      height,
      seed,
      { seconds: renderer?.elapsedSeconds() ?? 0, progress },
    );
    // Whatever is on screen now (the printed still, or the old course and
    // its lead-in) is where the new course starts from.
    const shown = shownPose(el);
    const layout = layoutOf(el, page.getBoundingClientRect());
    old?.animation.cancel();
    old?.lead?.cancel();
    const animation = el.animate(plan.travel, {
      duration: plan.duration,
      iterations: Infinity,
      easing: "linear",
      fill: "both",
    });
    animation.pause();
    animation.currentTime = progress * plan.duration;
    const lead = leadIn(el, shown, old?.layout, layout);
    renderer?.setCourse(
      el.dataset.fish as Fish,
      plan.duration,
      progress * plan.duration,
      plan.turns,
      plan.spineAngles,
    );
    return { duration: plan.duration, animation, lead, layout };
  }
  // A reflow moves the pools and resizes the fish a frame or more before
  // the new course is charted. In this same frame, after layout and before
  // paint, hold each fish where and as large as it was on the page, then
  // ease it back into its course.
  function realign() {
    const bounds = page.getBoundingClientRect();
    for (const [index, school] of schools.entries()) {
      if (!school) continue;
      const el = fish[index];
      const was = school.layout,
        now = layoutOf(el, bounds);
      if (
        Math.hypot(was.x - now.x, was.y - now.y) < 0.5 &&
        Math.abs(was.width - now.width) < 0.5
      )
        continue;
      const shown = shownPose(el);
      school.lead?.cancel();
      school.lead = leadIn(el, shown, was, now);
      school.layout = now;
    }
    playback();
  }
  const resize = new ResizeObserver(() => {
    if (schools.length) realign();
    if (!pending) pending = requestAnimationFrame(measure);
  });

  // The fish start swimming once their first frames are drawn. If a still
  // never decodes, the travel starts anyway after a few seconds.
  function settle() {
    if (settled) return;
    settled = true;
    window.clearTimeout(settleTimer);
    playback();
  }
  const view = new IntersectionObserver(([entry]) => {
    if (entry.isIntersecting === inView) return;
    inView = entry.isIntersecting;
    playback();
  });

  // Runs after load, paint and an idle period: nothing here competes with
  // hydration, and the stills hold the page until the first frame is ready.
  function start() {
    started = true;
    cancelStart = undefined;
    renderer = createKoiRenderer(
      fish,
      (el, contact, returning) =>
        water?.release(el, contact, returning) ?? false,
      seed,
      settle,
    );
    settleTimer = window.setTimeout(settle, 4000);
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
    // Read the layout in a frame callback, before this frame's own layout,
    // then add the wake marks.
    pending = requestAnimationFrame(() => {
      measure();
      water = createWake(page);
      [page, ...spaces].forEach((el) => resize.observe(el));
      view.observe(page);
    });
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
      if (value && !started) cancelStart ??= whenSettled(start);
      else playback();
    },
    dispose() {
      enabled = false;
      disposed = true;
      cancelStart?.();
      window.clearTimeout(settleTimer);
      playback();
      renderer?.dispose();
      water?.dispose();
      schools.forEach(({ animation, lead }) => {
        animation.cancel();
        lead?.cancel();
      });
      cancelAnimationFrame(pending);
      resize.disconnect();
      view.disconnect();
      listeners.abort();
    },
  };
}
