import { createKoiRenderer } from "./koi-skin";
import { createWake } from "./koi-wake";
import { nextIdle, whenSettled } from "./idle";
import { entryProgress } from "./swim-entry";
import { leadDuration, leadEasing, leadFrames, leadOffset } from "./swim-lead";
import {
  pivot,
  planSwim,
  type Fish,
  type Place,
  type Pool,
} from "./swim-path";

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

// The pivot sits by the gills and the fish enters head first, so only the
// head and the body's depth lead it into view; the tail trails outside.
const headReach = 0.16;
// How long the koi swim under the sheet before it lifts. The drawing takes
// 850 ms to ease out of the still's pose and the lead-in 1.8 s or more to
// carry the fish into its course; by now both read as plain swimming.
const underWay = 1600;
// Milliseconds after navigation before the cover may open: the path is typed
// by 740 ms and the headline has settled under it.
const openAfter = 1900;
// When pond.css opens the cover without the script.
const selfOpens = 6000;

// The viewport in the page's own coordinates.
function viewOf(page: HTMLElement) {
  const bounds = page.getBoundingClientRect();
  return {
    top: -bounds.top,
    bottom: innerHeight - bounds.top,
    left: -bounds.left,
    right: innerWidth - bounds.left,
  };
}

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
  // The cover opening hides the pond under a sheet (pond.css) until open()
  // lifts it: the koi then start in place. Without it they swim in from
  // outside the screen.
  const opening = page.hasAttribute("data-opening");
  let openTimer = 0;
  // Lift the sheet once the path has been typed and the koi are under way.
  // A page restored to a scroll position opens at once.
  function open(lead = 0) {
    if (!opening || openTimer || page.dataset.opened !== undefined) return;
    const wait = scrollY > 0 ? 0 : Math.max(lead, openAfter - performance.now());
    openTimer = window.setTimeout(() => {
      // Past this the sheet has already lifted by itself (pond.css).
      page.dataset.opened = performance.now() < selfOpens ? "now" : "late";
    }, wait);
  }
  // Fish whose first course begins outside the screen: they swim into view.
  const offstage = new Set<HTMLElement>();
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
    if (!live) water?.fade();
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
    // The pond ends at the credit under the cover: the koi keep above it.
    const shore = page.querySelector(".cover-credit")?.getBoundingClientRect();
    const floor = shore ? shore.top - bounds.top : undefined;
    const sizes = fish.map((el) => [el.offsetWidth, el.offsetHeight]);
    if (!bounds.width || sizes.some(([width, height]) => !width || !height))
      return;
    const geometry = JSON.stringify([pools, bounds.width, sizes, floor]);
    if (geometry === measured) return;
    measured = geometry;
    const run = ++generation;
    // Plan one fish per task: a whole waterway is tens of milliseconds of
    // arithmetic on a slow phone.
    void (async () => {
      for (const [index, el] of fish.entries()) {
        if (index) await nextIdle();
        if (run !== generation || disposed) return;
        schools[index] = chart(
          el,
          index,
          pools,
          bounds.width,
          sizes[index],
          floor,
        );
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
    floor?: number,
  ) {
    const old = schools[index],
      elapsed = Number(old?.animation.currentTime ?? 0);
    let progress = old ? (elapsed % old.duration) / old.duration : 0;
    const layout = layoutOf(el, page.getBoundingClientRect());
    const planAt = (progress: number) =>
      planSwim(
        el.dataset.fish as Fish,
        pools,
        pageWidth,
        width,
        height,
        seed,
        { seconds: renderer?.elapsedSeconds() ?? 0, progress },
        floor,
      );
    let plan = planAt(progress);
    // On a visit that has not shown its koi yet, the first course starts
    // where the fish is still outside the screen, so it enters swimming.
    // Plan again from there: the pace along the route follows the tail beat.
    const entry =
      !old && !settled && !opening
        ? entryProgress(plan.travel, layout, width * headReach, viewOf(page))
        : undefined;
    if (entry === undefined) offstage.delete(el);
    else {
      offstage.add(el);
      progress = entry;
      plan = planAt(progress);
    }
    // Whatever is on screen now (the printed still, or the old course and
    // its lead-in) is where the new course starts from.
    const shown = shownPose(el);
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
    // A fish entering from outside has no pose on screen to drift from.
    const lead =
      entry === undefined ? leadIn(el, shown, old?.layout, layout) : undefined;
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
    renderer?.sizeInk();
    if (!pending) pending = requestAnimationFrame(measure);
  });

  // The pointer stirs ink into the water of the cove (pond-ink.ts, where
  // the browser has WebGPU). Its place is read once a frame, and only while
  // it is over the pond.
  const inkCanvas = page.querySelector<HTMLCanvasElement>(".pond-ink");
  let pointer: { x: number; y: number } | undefined,
    pointerFrame = 0;
  function stir() {
    pointerFrame = 0;
    if (!pointer || !inkCanvas || !running()) return;
    const pond = inkCanvas.getBoundingClientRect();
    const x = (pointer.x - pond.left) / pond.width,
      y = (pointer.y - pond.top) / pond.height;
    pointer = undefined;
    if (x >= 0 && x <= 1 && y >= 0 && y <= 1) renderer?.stir(0, x, 1 - y);
  }
  // The koi stir it too: a dozen times a second each tail reports where it
  // is, and the ink draws the stroke between two reports. Only while the
  // pond is running and on screen, so the water settles when it is not.
  let tailTimer = 0;
  function trail() {
    if (!inkCanvas || !renderer?.inked || !running()) return;
    const pond = inkCanvas.getBoundingClientRect();
    if (pond.bottom < 0 || pond.top > innerHeight) return;
    const bounds = page.getBoundingClientRect();
    for (const [index, el] of fish.entries()) {
      const school = schools[index],
        course = transformOf(el);
      if (!school || !course) continue;
      const species = el.dataset.fish as Fish,
        at = pivot[species];
      // Four fifths of the way from the pivot to the tail, on the midline.
      const tail = course.transformPoint({
        x: ((species === "sumi" ? 1 : 0) - at.x) * 0.8 * el.offsetWidth,
        y: (0.5 - at.y) * el.offsetHeight,
      });
      const x = (bounds.left + school.layout.x + tail.x - pond.left) / pond.width,
        y = (bounds.top + school.layout.y + tail.y - pond.top) / pond.height;
      if (x >= 0 && x <= 1 && y >= 0 && y <= 1)
        renderer.stir(index + 1, x, 1 - y);
    }
  }
  const watchPointer = (event: PointerEvent) => {
    pointer = { x: event.clientX, y: event.clientY };
    pointerFrame ||= requestAnimationFrame(stir);
  };

  // The fish start swimming once their first frames are drawn. If a still
  // never decodes, the travel starts anyway after a few seconds.
  function settle() {
    if (settled) return;
    settled = true;
    window.clearTimeout(settleTimer);
    playback();
    // pond.css keeps the koi out of sight until now, then lets them surface
    // already swimming: the swap from still to drawing and the first frames
    // of the travel happen unseen.
    // Koi that enter from outside the screen need no fade; the others surface.
    page.dataset.koi =
      opening || offstage.size === fish.length ? "swimming" : "surfacing";
    open(underWay);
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
      inkCanvas ?? undefined,
    );
    settleTimer = window.setTimeout(settle, 4000);
    // Read the layout in a frame callback, before this frame's own layout,
    // then add the wake marks.
    pending = requestAnimationFrame(() => {
      measure();
      water = createWake(page);
      [page, ...spaces].forEach((el) => resize.observe(el));
      view.observe(page);
    });
    if (inkCanvas) {
      window.addEventListener("pointermove", watchPointer, {
        passive: true,
        signal: listeners.signal,
      });
      tailTimer = window.setInterval(trail, 80);
    }
  }
  document.addEventListener("visibilitychange", playback, {
    signal: listeners.signal,
  });
  return {
    setSwimming(value: boolean) {
      enabled = value;
      if (value && !started) cancelStart ??= whenSettled(start);
      else playback();
      // No swim on this visit (Save-Data): show the printed stills.
      if (!value && !started) {
        page.dataset.koi = "still";
        open();
      }
    },
    dispose() {
      enabled = false;
      disposed = true;
      cancelStart?.();
      window.clearTimeout(settleTimer);
      window.clearTimeout(openTimer);
      playback();
      renderer?.dispose();
      water?.dispose();
      schools.forEach(({ animation, lead }) => {
        animation.cancel();
        lead?.cancel();
      });
      cancelAnimationFrame(pending);
      cancelAnimationFrame(pointerFrame);
      window.clearInterval(tailTimer);
      resize.disconnect();
      view.disconnect();
      listeners.abort();
    },
  };
}
