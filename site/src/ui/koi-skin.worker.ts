import { boneCount, createSkeleton, vertexStride } from "./koi-rig";
import type { SkinBackend } from "./koi-skin-gpu";
import {
  skinPadding,
  type SkinCommand,
  type SkinEngine,
  type SkinEvent,
} from "./koi-skin-protocol";
import { spineStations, type Fish } from "./swim-path";
import { tailReleasePhase, tailReturnPhase } from "./swim-rhythm";

// Image-space coordinates start at the upper left. The extra transparent space
// around the engraving gives the caudal lobes room to sweep past its outline.
const vertexSource = `
  precision highp float;
  attribute vec2 texcoord;
  attribute vec4 anatomy;
  attribute vec4 frontFins;
  attribute vec4 rearFins;
  uniform vec4 vertebrae[${boneCount}];
  uniform vec4 motion[5];
  uniform vec3 proportions;
  uniform float articulation;
  varying mediump vec2 inkUv;
  void main() {
    vec2 p = vec2(texcoord.x, texcoord.y * proportions.x);
    p += anatomy.xy * motion[3].xy;
    p += vec2(dot(frontFins, motion[0]), dot(frontFins, motion[1]));
    p += vec2(dot(rearFins.xy, motion[2].xy), dot(rearFins.xy, motion[2].zw));

    float lobe = rearFins.z;
    float caudal = anatomy.z;
    float lobeDelta = motion[3].w - motion[3].z;
    p.x += caudal * proportions.z * .009 * (lobe - .5) * lobeDelta;
    p.y += anatomy.w * motion[4].x + caudal * .016 * (motion[3].z + lobeDelta * lobe);

    int left = int(min(floor(rearFins.w), ${boneCount - 2}.0));
    vec4 bone = mix(vertebrae[left], vertebrae[left+1], rearFins.w - float(left));
    vec2 posed = bone.xy + mat2(bone.z, bone.w, -bone.w, bone.z) * p;
    posed.y *= proportions.y;

    const vec2 margin = vec2(${skinPadding.x}, ${skinPadding.y});
    vec2 padded = (mix(texcoord, posed, articulation) + margin) / (1.0 + 2.0 * margin);
    gl_Position = vec4(padded * vec2(2., -2.) + vec2(-1., 1.), 0., 1.);
    inkUv = texcoord;
  }`;
const fragmentSource = `
  precision mediump float;
  uniform sampler2D ink;
  uniform float tone;
  varying mediump vec2 inkUv;
  // The ink is premultiplied: dimming scales the colour and keeps the alpha.
  void main() { gl_FragColor = texture2D(ink, inkUv) * vec4(vec3(tone), 1.0); }`;

function notify(type: "fallback", fish: Fish) {
  self.postMessage({ type, fish } satisfies SkinEvent);
}

function makeProgram(gl: WebGLRenderingContext) {
  const program = gl.createProgram();
  if (!program) throw new Error("Could not allocate a koi mesh program");
  for (const [kind, source] of [
    [gl.VERTEX_SHADER, vertexSource],
    [gl.FRAGMENT_SHADER, fragmentSource],
  ] as const) {
    const shader = gl.createShader(kind);
    if (!shader) throw new Error("Could not allocate a koi mesh shader");
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS))
    throw new Error(gl.getProgramInfoLog(program) ?? "Could not link koi mesh");
  gl.useProgram(program);
  return program;
}

type Rig = ReturnType<typeof createSkeleton>;

function makeGlSkin(
  canvas: OffscreenCanvas,
  bitmap: ImageBitmap,
  rig: Rig,
  onLoss: () => void,
): SkinBackend {
  const gl = canvas.getContext("webgl", {
    alpha: true,
    antialias: false,
    depth: false,
    stencil: false,
    premultipliedAlpha: true,
    powerPreference: "high-performance",
  });
  if (!gl) throw new Error("WebGL unavailable");

  // Each canvas owns its context. Releasing it also releases all partially
  // created GPU objects if a device loses a context during initialization.
  const release = () => {
    canvas.removeEventListener("webglcontextlost", onLoss);
    if (!gl.isContextLost())
      gl.getExtension("WEBGL_lose_context")?.loseContext();
  };
  try {
    const program = makeProgram(gl);
    const articulation = gl.getUniformLocation(program, "articulation");
    const vertebrae = gl.getUniformLocation(program, "vertebrae[0]");
    const motion = gl.getUniformLocation(program, "motion[0]");
    const tone = gl.getUniformLocation(program, "tone");
    gl.uniform1f(tone, 1);
    gl.uniform3f(
      gl.getUniformLocation(program, "proportions"),
      rig.aspect,
      1 / rig.aspect,
      rig.tailDirection,
    );
    const texture = gl.createTexture();
    const vertices = gl.createBuffer();
    const triangles = gl.createBuffer();
    if (!texture || !vertices || !triangles)
      throw new Error("Could not allocate koi mesh buffers");
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bitmap);
    gl.uniform1i(gl.getUniformLocation(program, "ink"), 0);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, triangles);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, rig.indices, gl.STATIC_DRAW);
    gl.bindBuffer(gl.ARRAY_BUFFER, vertices);
    gl.bufferData(gl.ARRAY_BUFFER, rig.vertices, gl.STATIC_DRAW);
    for (const [name, size, offset] of [
      ["texcoord", 2, 0],
      ["anatomy", 4, 2],
      ["frontFins", 4, 6],
      ["rearFins", 4, 10],
    ] as const) {
      const location = gl.getAttribLocation(program, name);
      gl.enableVertexAttribArray(location);
      gl.vertexAttribPointer(
        location,
        size,
        gl.FLOAT,
        false,
        vertexStride * 4,
        offset * 4,
      );
    }
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.clearColor(0, 0, 0, 0);
    canvas.addEventListener("webglcontextlost", onLoss);

    return {
      release,
      resize(width: number, height: number) {
        if (canvas.width !== width) canvas.width = width;
        if (canvas.height !== height) canvas.height = height;
        gl.viewport(0, 0, width, height);
      },
      draw(amount: number) {
        gl.uniform1f(articulation, amount);
        gl.uniform4fv(vertebrae, rig.palette);
        gl.uniform4fv(motion, rig.motion);
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.drawElements(gl.TRIANGLES, rig.indices.length, gl.UNSIGNED_SHORT, 0);
      },
      setTone: (value: number) => gl.uniform1f(tone, value),
      flush: () => gl.flush(),
    };
  } catch (error) {
    release();
    throw error;
  }
}

// The pose and the tail's wake are the same on either engine: the backend
// only draws the rig's palette.
function makeSkin(fish: Fish, rig: Rig, backend: SkinBackend) {
  const tip = new Float32Array(2);
  let lastStroke: number | undefined,
    lastPose = -Infinity,
    firstPaint: number | undefined;
  return {
    release: backend.release,
    resize: backend.resize,
    setTone: backend.setTone,
    flush: backend.flush,
    paint(
      seconds: number,
      turn: number,
      pulse: number,
      stations?: Float32Array,
    ) {
      firstPaint ??= seconds;
      const t = Math.min(1, (seconds - firstPaint) / 0.85);
      const previousU = tip[0],
        previousV = tip[1];
      const phase = rig.updatePose(seconds, turn, pulse, stations);
      rig.writeTailTip(tip);
      const cycle = 2 * Math.PI;
      const beat = Math.floor((phase - tailReleasePhase) / cycle);
      const returning = phase - beat * cycle >= tailReturnPhase;
      const stroke = 2 * beat + Number(returning);
      const dt = seconds - lastPose;
      if (
        lastStroke !== undefined &&
        lastStroke !== stroke &&
        dt > 0 &&
        dt < 0.25 &&
        t === 1
      ) {
        self.postMessage({
          type: "wake",
          fish,
          contact: {
            u: tip[0],
            v: tip[1],
            du: (tip[0] - previousU) / dt,
            dv: (tip[1] - previousV) / dt,
          },
          returning,
        } satisfies SkinEvent);
      }
      lastPose = seconds;
      lastStroke = stroke;
      backend.draw(t * t * (3 - 2 * t));
    },
  };
}

type Course = {
  duration: number;
  offset: number;
  turns: Float32Array;
  spineAngles: Float32Array;
};
type Actor = {
  skin?: ReturnType<typeof makeSkin>;
  // Counts mounts, so a slow one that was replaced does not take the canvas.
  mount?: number;
  size?: { width: number; height: number };
  course?: Course;
  visible: boolean;
  tone?: number;
  stations: Float32Array;
  pulseAt: number;
  pulseStrength: number;
};
const actors: Record<Fish, Actor> = {
  sumi: {
    visible: true,
    pulseAt: -Infinity,
    pulseStrength: 0,
    stations: new Float32Array(spineStations),
  },
  gin: {
    visible: true,
    pulseAt: -Infinity,
    pulseStrength: 0,
    stations: new Float32Array(spineStations),
  },
};
const school = Object.values(actors);
let ink: ReturnType<typeof import("./pond-ink").createInk> | undefined,
  inkSize: { width: number; height: number } | undefined,
  inkDark: boolean | undefined;
let runningSince: number | null = null;
let accumulated = 0;
let frame: number | undefined;
const frameMs = 1000 / 60;
const useRAF = typeof self.requestAnimationFrame === "function";
const clock = (now: number) =>
  accumulated + (runningSince === null ? 0 : now - runningSince);

function draw(actor: Actor, elapsed: number) {
  let turn = 0;
  if (actor.course) {
    const { duration, offset, turns, spineAngles } = actor.course;
    const progress = (((elapsed + offset) % duration) + duration) % duration;
    const index = (progress / duration) * (turns.length - 1);
    const lower = Math.min(turns.length - 2, Math.floor(index));
    const fraction = index - lower;
    turn = turns[lower] + (turns[lower + 1] - turns[lower]) * fraction;
    for (let station = 0; station < actor.stations.length; station++) {
      const k = lower * actor.stations.length + station;
      actor.stations[station] =
        spineAngles[k] +
        (spineAngles[k + actor.stations.length] - spineAngles[k]) * fraction;
    }
  }
  const age = Math.max(0, elapsed - actor.pulseAt);
  const pulse =
    age < 2300
      ? actor.pulseStrength *
        Math.sin((Math.PI * age) / 2300) ** 2 *
        Math.exp(-age / 1500)
      : 0;
  actor.skin?.paint(
    elapsed / 1000,
    turn,
    pulse,
    actor.course ? actor.stations : undefined,
  );
}

function tick(now: number) {
  frame = undefined;
  const elapsed = clock(now);
  for (const actor of school)
    if (actor.skin && actor.visible) draw(actor, elapsed);
  schedule();
}

function schedule() {
  const needed =
    runningSince !== null && school.some((a) => a.visible && a.skin);
  if (needed && frame === undefined) {
    // Without rAF in the worker (a browser with OffscreenCanvas but no worker
    // rAF; current Chrome, Firefox and Safari all have it), wake on a fixed 60 Hz grid of
    // performance.now() instead of chaining 16.7 ms timeouts, which add each
    // callback's lateness to the next one and drift into uneven frames.
    frame = useRAF
      ? self.requestAnimationFrame(tick)
      : self.setTimeout(
          () => tick(performance.now()),
          Math.max(1, frameMs - (performance.now() % frameMs)),
        );
  } else if (!needed && frame !== undefined) {
    if (useRAF) self.cancelAnimationFrame(frame);
    else self.clearTimeout(frame);
    frame = undefined;
  }
}

self.addEventListener("message", ({ data }: MessageEvent<SkinCommand>) => {
  const now = performance.now();
  const elapsed = clock(now);
  if (data.type === "flow") {
    accumulated = data.elapsed;
    runningSince =
      data.startedAt === null ? null : data.startedAt - performance.timeOrigin;
    schedule();
    return;
  }
  if (data.type === "ink") {
    const { canvas, width, height } = data;
    void (async () => {
      try {
        if (!("gpu" in navigator)) return;
        const [{ device }, { createInk }] = await Promise.all([
          import("./koi-skin-gpu"),
          import("./pond-ink"),
        ]);
        const gpu = await device();
        if (!gpu) return;
        ink?.release();
        ink = undefined;
        // Stirs arriving before every pipeline is built are dropped, so the
        // first step never compiles inside a frame shared with the koi.
        const created = createInk(gpu, canvas, width, height);
        await created.warm();
        if (inkSize) created.resize(inkSize.width, inkSize.height);
        if (inkDark !== undefined) created.setDark(inkDark);
        ink = created;
      } catch (error) {
        console.warn("pond ink:", error);
      }
    })();
    return;
  }
  if (data.type === "ink-size") {
    inkSize = { width: data.width, height: data.height };
    ink?.resize(data.width, data.height);
    return;
  }
  if (data.type === "ink-dark") {
    inkDark = data.dark;
    ink?.setDark(data.dark);
    return;
  }
  if (data.type === "stir") {
    ink?.stir(data.source, data.x, data.y);
    return;
  }
  const actor = actors[data.fish];
  switch (data.type) {
    case "mount": {
      const fish = data.fish,
        turn = (actor.mount = (actor.mount ?? 0) + 1);
      const fallback = () => {
        actor.skin?.release();
        actor.skin = undefined;
        notify("fallback", fish);
        schedule();
      };
      actor.skin?.release();
      actor.skin = undefined;
      void (async () => {
        try {
          const rig = createSkeleton(fish);
          data.canvas.width = (actor.size ?? data).width;
          data.canvas.height = (actor.size ?? data).height;
          // WebGPU where the browser has it, WebGL everywhere else.
          let engine: SkinEngine = "webgpu";
          let backend =
            "gpu" in navigator
              ? await (
                  await import("./koi-skin-gpu")
                ).makeGpuSkin(data.canvas, data.bitmap, rig, fallback)
              : undefined;
          if (!backend) {
            engine = "webgl";
            backend = makeGlSkin(data.canvas, data.bitmap, rig, fallback);
          }
          if (actor.mount !== turn) return backend.release();
          actor.skin = makeSkin(fish, rig, backend);
          const { width, height } = actor.size ?? data;
          actor.skin.resize(width, height);
          if (actor.tone !== undefined) actor.skin.setTone(actor.tone);
          draw(actor, clock(performance.now()));
          actor.skin.flush();
          schedule();
          // Let the first frame transfer to the placeholder before hiding its ink poster.
          self.setTimeout(() => {
            if (actor.skin && actor.mount === turn)
              self.postMessage({ type: "ready", fish, engine } satisfies SkinEvent);
          }, 0);
        } catch (error) {
          console.warn("koi skin:", error);
          if (actor.mount === turn) fallback();
        } finally {
          data.bitmap.close();
        }
      })();
      break;
    }
    case "size":
      actor.size = { width: data.width, height: data.height };
      if (actor.skin) {
        actor.skin.resize(data.width, data.height);
        draw(actor, elapsed);
      }
      break;
    case "course":
      actor.course =
        data.turns.length > 1 &&
        data.spineAngles?.length ===
          data.turns.length * actor.stations.length &&
        data.duration > 0
          ? {
              duration: data.duration,
              turns: data.turns,
              spineAngles: data.spineAngles,
              offset: data.offset,
            }
          : undefined;
      break;
    case "visible":
      actor.visible = data.visible;
      break;
    case "tone":
      actor.tone = data.tone;
      if (actor.skin) {
        actor.skin.setTone(data.tone);
        draw(actor, elapsed);
      }
      break;
    case "pulse":
      actor.pulseAt = elapsed;
      actor.pulseStrength = data.strength;
      break;
  }
  schedule();
});
