import {
  compute,
  effect,
  frame,
  pingPongStorage,
  storage,
  surface,
  type Gpu,
} from "vgpu";
import advectDyeWgsl from "./ink/advect-dye.wgsl";
import advectVelocityWgsl from "./ink/advect-velocity.wgsl";
import curlWgsl from "./ink/curl.wgsl";
import displayWgsl from "./ink/display.wgsl";
import divergenceWgsl from "./ink/divergence.wgsl";
import pressureWgsl from "./ink/pressure.wgsl";
import projectWgsl from "./ink/project.wgsl";
import vorticityWgsl from "./ink/vorticity.wgsl";

// The pointer stirs ink into the pond's water: a small fluid solver on the
// koi's own WebGPU device, after the vgpu "Interactive Fluid" example. The
// water is still, and nothing runs, until the pointer moves over the pond;
// the solver stops again once the ink has thinned away.

const fixedStep = 1 / 60;
// How long after the last stroke the water keeps moving, in milliseconds.
const settles = 5500;

export function createInk(
  gpu: Gpu,
  canvas: OffscreenCanvas,
  width: number,
  height: number,
) {
  // A grid of 128 x 72 cells, laid along the pond's longer side.
  const wide = width >= height;
  const grid = wide ? ([128, 72] as const) : ([72, 128] as const);
  const dyeSize = [grid[0] * 4, grid[1] * 4] as const;
  const cells = grid[0] * grid[1],
    dyeCells = dyeSize[0] * dyeSize[1];
  const groups = [grid[0] / 8, grid[1] / 8] as const,
    dyeGroups = [dyeSize[0] / 8, dyeSize[1] / 8] as const;

  const out = surface(gpu, canvas, {
    size: [width, height],
    alphaMode: "premultiplied",
    clearColor: [0, 0, 0, 0],
  });
  const velocity = pingPongStorage(gpu, cells * 8),
    dye = pingPongStorage(gpu, dyeCells * 4),
    pressure = pingPongStorage(gpu, cells * 4),
    divergence = storage(gpu, cells * 4, "read-write"),
    curl = storage(gpu, cells * 4, "read-write");
  const withGrid = (shader: typeof curlWgsl) =>
    compute(gpu, shader, { set: { grid: { size: grid, dye_size: dyeSize } } });
  const pass = {
    advectVelocity: withGrid(advectVelocityWgsl),
    curl: withGrid(curlWgsl),
    vorticity: withGrid(vorticityWgsl),
    divergence: withGrid(divergenceWgsl),
    pressure: withGrid(pressureWgsl),
    project: withGrid(projectWgsl),
    advectDye: withGrid(advectDyeWgsl),
    display: effect(gpu, displayWgsl, {
      set: {
        config: {
          output_size: [width, height],
          dye_size: dyeSize,
          tone: 0,
          strength: 0.3,
        },
      },
    }),
  };

  let aspect = width / height;
  // What stirs the water: the pointer and the two koi. Each keeps the
  // stroke it has made since the last step, in pond coordinates with +Y up.
  const sources = [0, 1, 2].map(() => ({
    from: [0.5, 0.5] as [number, number],
    to: [0.5, 0.5] as [number, number],
    speed: [0, 0] as [number, number],
    // Steps the stroke still pushes for.
    left: 0,
    ink: 0,
    push: 0,
    at: -Infinity,
  }));
  let lastStir = -Infinity;
  let loop = 0,
    previous = 0,
    owed = 0,
    stopped = false;

  function step() {
    const stir = {
      strokes: sources.map((source) => ({
        start: source.from,
        end: source.to,
        velocity: source.speed,
        ink: source.left > 0 ? source.ink : 0,
        push: source.left > 0 ? source.push : 0,
      })),
      aspect,
    };
    pass.advectVelocity
      .set({ stir, src: velocity.read, dst: velocity.write })
      .dispatch(...groups);
    velocity.swap();
    pass.curl.set({ velocity: velocity.read, curl }).dispatch(...groups);
    pass.vorticity
      .set({ src: velocity.read, curl, dst: velocity.write })
      .dispatch(...groups);
    velocity.swap();
    pass.divergence
      .set({ velocity: velocity.read, divergence })
      .dispatch(...groups);
    for (let i = 0; i < 3; i++) {
      pass.pressure
        .set({
          params: { decay: i === 0 ? 0.8 : 1 },
          src: pressure.read,
          divergence,
          dst: pressure.write,
        })
        .dispatch(...groups);
      pressure.swap();
    }
    pass.project
      .set({ src: velocity.read, pressure: pressure.read, dst: velocity.write })
      .dispatch(...groups);
    velocity.swap();
    pass.advectDye
      .set({ stir, src: dye.read, velocity: velocity.read, dst: dye.write })
      .dispatch(...dyeGroups);
    dye.swap();
    // The strokes are spent; their push fades over the next two steps.
    for (const source of sources) {
      source.from = source.to;
      if (source.left > 0) {
        source.left--;
        source.speed = [source.speed[0] * 0.45, source.speed[1] * 0.45];
      }
    }
  }

  function render(strength: number) {
    pass.display.set({ config: { strength }, dye: dye.read });
    frame(gpu, (now) => now.pass(out, pass.display));
  }

  function tick(now: number) {
    loop = 0;
    if (stopped) return;
    const rest = now - lastStir;
    if (rest > settles) {
      // Leave the canvas clear, and the water where it is.
      render(0);
      return;
    }
    owed += Math.min((now - previous) / 1000, 1 / 30);
    previous = now;
    for (let steps = 0; owed >= fixedStep && steps < 2; steps++) {
      owed -= fixedStep;
      step();
    }
    // The last of the ink fades with the final second.
    render(0.3 * Math.min(1, (settles - rest) / 1000));
    loop = self.requestAnimationFrame(tick);
  }

  return {
    // Source 0 is the pointer, 1 and 2 the koi's tails. It is now at
    // (x, y): 0..1 across the pond, +Y up.
    stir(index: number, x: number, y: number) {
      const source = sources[index];
      if (!source) return;
      const now = performance.now();
      const dt = (now - source.at) / 1000;
      // The pointer reports every frame, a koi a dozen times a second.
      if (dt > (index === 0 ? 0.15 : 0.4)) {
        // A new stroke starts where the source is: no streak across the pond.
        source.from = source.to = [x, y];
        source.speed = [0, 0];
        source.left = 0;
      } else {
        const span = Math.max(0.004, dt);
        source.to = [x, y];
        source.speed = [
          Math.max(-2.5, Math.min(2.5, (x - source.from[0]) / span)),
          Math.max(-2.5, Math.min(2.5, (y - source.from[1]) / span)),
        ];
        const pace = Math.hypot(...source.speed);
        if (index === 0) {
          // A faster stroke lays more ink; a resting pointer lays none.
          source.ink = Math.min(1, pace / 0.9);
          source.push = 0.7;
        } else {
          // A koi leaves a thin thread and drags the water after its tail.
          source.ink = 0.22;
          source.push = 1.25;
        }
        source.left = 2;
      }
      source.at = now;
      lastStir = now;
      if (!loop && !stopped) {
        previous = now;
        owed = 0;
        loop = self.requestAnimationFrame(tick);
      }
    },
    resize(nextWidth: number, nextHeight: number) {
      out.resize([nextWidth, nextHeight]);
      aspect = nextWidth / nextHeight;
      pass.display.set({ config: { output_size: [nextWidth, nextHeight] } });
    },
    setDark(dark: boolean) {
      pass.display.set({ config: { tone: dark ? 1 : 0 } });
    },
    // Every pipeline, not just the display: vgpu compiles lazily, and the
    // seven compute passes would otherwise compile inside the first step,
    // the moment a koi's tail first stirs the water.
    async warm() {
      await Promise.all([
        pass.display.compile(out),
        pass.advectVelocity.compile(),
        pass.curl.compile(),
        pass.vorticity.compile(),
        pass.divergence.compile(),
        pass.pressure.compile(),
        pass.project.compile(),
        pass.advectDye.compile(),
      ]);
    },
    release() {
      stopped = true;
      if (loop) self.cancelAnimationFrame(loop);
      out.dispose();
      for (const buffer of [
        velocity.read,
        velocity.write,
        dye.read,
        dye.write,
        pressure.read,
        pressure.write,
        divergence,
        curl,
      ])
        (buffer as unknown as { destroy(): void }).destroy();
    },
  };
}
