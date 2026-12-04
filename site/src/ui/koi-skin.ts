import {
  skinPadding,
  filmPadding,
  filmGrid,
  koiTone,
  type TailContact,
  type SkinCommand,
  type SkinEvent,
} from "./koi-skin-protocol";
import type { Fish } from "./swim-path";
import { filmTiming } from "./koi-film-timing";
import filmTips from "./koi-film-tips.json";
import { createTurnWake } from "./koi-wake-turns";
import { compactScreen, nextIdle } from "./idle";
import { koiFilm } from "./koi-art";

const { columns, rows } = filmGrid;

function frameStyle(padding: { x: number; y: number }) {
  return {
    left: -100 * padding.x + "%",
    top: -100 * padding.y + "%",
    width: 100 * (1 + 2 * padding.x) + "%",
    height: 100 * (1 + 2 * padding.y) + "%",
  };
}

function drawingSize(el: HTMLElement, cap: number) {
  const density = Math.min(devicePixelRatio || 1, cap);
  return {
    width: Math.max(
      1,
      Math.round(el.offsetWidth * (1 + 2 * skinPadding.x) * density),
    ),
    height: Math.max(
      1,
      Math.round(el.offsetHeight * (1 + 2 * skinPadding.y) * density),
    ),
  };
}

// Decoding from the file's bytes happens off the main thread. Converting the
// <img> itself decodes it again synchronously, which blocks a slow phone.
async function inkBitmap(image: HTMLImageElement) {
  const options = { premultiplyAlpha: "premultiply" } as const;
  await image.decode();
  try {
    // The <img> has just loaded these bytes; reuse them without revalidating.
    const response = await fetch(image.currentSrc || image.src, {
      cache: "force-cache",
    });
    if (response.ok)
      return await createImageBitmap(await response.blob(), options);
  } catch {
    /* Fall back to the element below. */
  }
  return createImageBitmap(image, options);
}

export function createKoiRenderer(
  elements: HTMLElement[],
  release: (
    el: HTMLElement,
    contact: TailContact,
    returning: boolean,
  ) => boolean,
  seed: number,
  // Called once every fish shows its first frame, or has kept its still.
  onSettled: () => void = () => {},
  // The canvas the pointer's ink is drawn on, where the browser has WebGPU.
  // It starts when startInk() is called.
  water?: HTMLCanvasElement,
) {
  // A phone's koi is small on a dense screen, so it is drawn at the screen's
  // own density: two canvases of about half a megapixel. A desktop's koi is
  // larger than its 960px drawing can fill beyond 1.5x.
  const densityCap = compactScreen() ? 3 : 1.5;
  let worker: Worker | undefined;
  let running = false;
  let disposed = false;
  let runningSince = 0;
  let elapsed = 0;
  const animationTime = () =>
    elapsed + (running ? performance.now() - runningSince : 0);
  const actors = new Map(
    elements.map((el) => {
      const fish = el.dataset.fish as Fish;
      const actor = {
        el,
        fish,
        wake: createTurnWake(seed ^ (fish === "gin" ? 0x6b4b626b : 0xb784cdd9)),
        image: el.querySelector<HTMLImageElement>(".koi-still")!,
        visible: true,
        settled: false,
        mode: "pending" as "pending" | "mesh" | "film",
        surface: undefined as HTMLElement | undefined,
        film: undefined as Animation | undefined,
        filmWake: undefined as
          | Pick<ReturnType<typeof filmTiming>, "duration" | "releases">
          | undefined,
        wakeTimer: undefined as number | undefined,
      };
      return [fish, actor] as const;
    }),
  );
  type Actor = NonNullable<ReturnType<typeof actors.get>>;
  let announced = false;
  function settle(actor: Actor) {
    actor.settled = true;
    if (announced || disposed) return;
    if ([...actors.values()].every((other) => other.settled)) {
      announced = true;
      onSettled();
    }
  }
  // Wait two frames so the first drawn frame is on screen before the still
  // starts to fade. The crossfade never passes through an empty frame.
  function reveal(actor: Actor, ink: "swim" | "film") {
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        if (disposed || actor.mode !== (ink === "swim" ? "mesh" : "film"))
          return;
        actor.el.dataset.ink = ink;
        settle(actor);
      }),
    );
  }

  function post(message: SkinCommand, transfer: Transferable[] = []) {
    worker?.postMessage(message, transfer);
  }
  function releaseOnTurn(
    actor: Actor,
    contact: TailContact,
    returning: boolean,
  ) {
    if (
      actor.wake.allows(animationTime(), returning) &&
      !release(actor.el, contact, returning)
    )
      actor.wake.clearStroke();
  }
  function scheduleFilmWake(actor: Actor) {
    window.clearTimeout(actor.wakeTimer);
    const wake = actor.filmWake;
    if (disposed || !running || !actor.visible || !wake || !actor.film) return;
    const time = Number(actor.film.currentTime);
    const lap = Math.floor(time / wake.duration);
    const within = time - lap * wake.duration;
    const next = wake.releases.findIndex((event) => event.time > within);
    const cycle = next === -1 ? lap + 1 : lap;
    const beat = Math.max(0, next);
    const event = wake.releases[beat];
    const target = cycle * wake.duration + event.time;
    actor.wakeTimer = window.setTimeout(
      () => {
        const lag = Number(actor.film?.currentTime) - target;
        // The compositor may have paused or the tab may have been throttled.
        // Read the sheet's playhead and discard a strike that is already past.
        if (running && !disposed && actor.visible && lag >= 0 && lag < 170) {
          releaseOnTurn(
            actor,
            filmTips[actor.fish][event.returning ? "return" : "push"],
            event.returning,
          );
        }
        scheduleFilmWake(actor);
      },
      Math.max(20, target - time + 12),
    );
  }
  function playFilm(actor: Actor) {
    if (!actor.film) return;
    if (running && actor.visible) {
      actor.film.currentTime = animationTime();
      actor.film.play();
    } else {
      actor.film.pause();
    }
    scheduleFilmWake(actor);
  }
  // On browsers without worker WebGL, play poses baked from the same skeleton.
  function showFilm(actor: Actor) {
    if (disposed || actor.mode === "film") return;
    actor.mode = "film";
    delete actor.el.dataset.ink;
    if (actor.surface) {
      onScreen.unobserve(actor.surface);
      actor.surface.remove();
    }
    const mask = document.createElement("div");
    const sheet = new Image();
    mask.className = "koi-film";
    Object.assign(mask.style, frameStyle(filmPadding));
    sheet.alt = "";
    sheet.style.width = columns * 100 + "%";
    sheet.style.height = rows * 100 + "%";
    sheet.decoding = "async";
    sheet.src = koiFilm(actor.fish);
    mask.append(sheet);
    actor.image.after(mask);
    actor.surface = mask;
    onScreen.observe(mask);
    sheet
      .decode()
      .then(() => {
        if (disposed) return;
        const { frames, duration, releases } = filmTiming(actor.fish);
        actor.film = sheet.animate(frames, {
          duration,
          iterations: Infinity,
          fill: "both",
        });

        // The baked release point belongs to the exact tile that hits the water.
        actor.filmWake = { duration, releases };
        playFilm(actor);
        reveal(actor, "film");
      })
      .catch(() => settle(actor));
    if ([...actors.values()].every((other) => other.mode === "film")) {
      worker?.terminate();
      worker = undefined;
    }
  }

  async function mount(actor: Actor) {
    if (!worker) return showFilm(actor);
    let bitmap: ImageBitmap | undefined;
    try {
      bitmap = await inkBitmap(actor.image);
      if (disposed || !worker || actor.mode !== "pending") return;
      const canvas = document.createElement("canvas");
      canvas.className = "koi-skin";
      Object.assign(canvas.style, frameStyle(skinPadding));
      actor.image.after(canvas);
      actor.surface = canvas;
      onScreen.observe(canvas);
      const offscreen = canvas.transferControlToOffscreen();
      post(
        {
          type: "mount",
          fish: actor.fish,
          canvas: offscreen,
          bitmap,
          ...drawingSize(actor.el, densityCap),
        },
        [offscreen, bitmap],
      );
      bitmap = undefined;
    } catch {
      showFilm(actor);
    } finally {
      bitmap?.close();
    }
  }

  if (
    typeof Worker === "function" &&
    typeof createImageBitmap === "function" &&
    typeof HTMLCanvasElement.prototype.transferControlToOffscreen === "function"
  ) {
    try {
      worker = new Worker(new URL("./koi-skin.worker.ts", import.meta.url), {
        type: "module",
      });
      worker.onmessage = ({ data }: MessageEvent<SkinEvent>) => {
        const actor = actors.get(data.fish);
        if (!actor || disposed || actor.mode === "film") return;
        if (data.type === "wake") {
          if (running && actor.visible && actor.mode === "mesh")
            releaseOnTurn(actor, data.contact, data.returning);
        } else if (data.type === "fallback") showFilm(actor);
        else if (data.type === "ready" && actor.mode === "pending") {
          actor.mode = "mesh";
          if (actor.surface) actor.surface.dataset.engine = data.engine;
          reveal(actor, "swim");
        }
      };
      worker.onerror = () => actors.forEach(showFilm);
    } catch {
      /* The illustrated film works without a worker. */
    }
  }
  // The ink is soft: 880 pixels along the pond's longer side is plenty, which
  // is about half a desktop's pond and nearly all of a phone's.
  const inkSize = (canvas: HTMLCanvasElement) => {
    const scale = Math.min(1, 880 / Math.max(canvas.offsetWidth, canvas.offsetHeight, 1));
    return {
      width: Math.max(16, Math.round(canvas.offsetWidth * scale)),
      height: Math.max(16, Math.round(canvas.offsetHeight * scale)),
    };
  };
  let inked = false,
    inkMeasure = "";
  function startInk() {
    if (inked || disposed || !worker || !water || !("gpu" in navigator)) return;
    try {
      const size = inkSize(water);
      const offscreen = water.transferControlToOffscreen();
      post({ type: "ink", canvas: offscreen, ...size }, [offscreen]);
      post({ type: "ink-dark", dark: dark.matches });
      inkMeasure = JSON.stringify(size);
      inked = true;
    } catch {
      /* A canvas that was already handed over: the pond does without ink. */
    }
  }
  // The dark page prints a dimmer koi. The worker dims its own drawing.
  const dark = matchMedia("(prefers-color-scheme: dark)");
  const tone = () => {
    if (inked) post({ type: "ink-dark", dark: dark.matches });
    for (const fish of actors.keys())
      post({ type: "tone", fish, tone: koiTone[dark.matches ? "dark" : "light"] });
  };
  tone();
  dark.addEventListener("change", tone);
  const onScreen = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        const fish =
          entry.target.closest<HTMLElement>("[data-fish]")?.dataset.fish;
        const actor = actors.get(fish as Fish);
        if (!actor || actor.surface !== entry.target) continue;
        actor.visible = entry.isIntersecting;
        if (!actor.visible) actor.wake.clearStroke();
        post({ type: "visible", fish: actor.fish, visible: actor.visible });
        playFilm(actor);
      }
    },
    // A fish outside this margin stops drawing and keeps its last pose. One
    // viewport above and below, so a fast scroll never lands on a fish still
    // frozen in an old bend for the few frames the worker takes to resume.
    { rootMargin: "100% 64px" },
  );
  // One fish per idle slice keeps decoding and texture upload in short tasks.
  void (async () => {
    for (const actor of actors.values()) {
      if (disposed) return;
      await mount(actor);
      await nextIdle();
    }
  })();
  return {
    elapsedSeconds: () => animationTime() / 1000,
    setCourse(
      fish: Fish,
      duration: number,
      elapsed: number,
      turns: Float32Array,
      spineAngles: Float32Array,
    ) {
      const actor = actors.get(fish)!;
      const offset = elapsed - animationTime();
      actor.wake.setCourse(spineAngles, duration, offset);
      post({ type: "course", fish, duration, offset, turns, spineAngles }, [
        turns.buffer as ArrayBuffer,
        spineAngles.buffer as ArrayBuffer,
      ]);
      post({ type: "size", fish, ...drawingSize(actor.el, densityCap) });
    },
    setRunning(value: boolean) {
      if (value === running) return;
      elapsed = animationTime();
      runningSince = performance.now();
      running = value;
      // Worker setup and shader compilation can delay delivery. The same
      // instant drives the page's travel and the very first caudal stroke.
      post({
        type: "flow",
        elapsed,
        startedAt: running ? performance.timeOrigin + runningSince : null,
      });
      for (const actor of actors.values()) {
        if (!running) actor.wake.clearStroke();
        playFilm(actor);
      }
    },
    kick(fish: Fish, strength: number) {
      post({ type: "pulse", fish, strength });
    },
    startInk,
    // Whether the pond has ink to stir (WebGPU).
    get inked() {
      return inked;
    },
    // A source (0 the pointer, 1 and 2 the koi) is at (x, y) on the pond:
    // 0..1 across it, +Y up.
    stir(source: number, x: number, y: number) {
      if (inked) post({ type: "stir", source, x, y });
    },
    sizeInk() {
      if (!inked || !water) return;
      const size = inkSize(water),
        measure = JSON.stringify(size);
      if (measure === inkMeasure) return;
      inkMeasure = measure;
      post({ type: "ink-size", ...size });
    },
    dispose() {
      disposed = true;
      dark.removeEventListener("change", tone);
      onScreen.disconnect();
      worker?.terminate();
      for (const actor of actors.values()) {
        window.clearTimeout(actor.wakeTimer);
        actor.film?.cancel();
        actor.surface?.remove();
        delete actor.el.dataset.ink;
      }
    },
  };
}
