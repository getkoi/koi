import {
  draw,
  frame,
  geometry,
  init,
  sampler,
  surface,
  texture,
  type Gpu,
} from "vgpu";
import meshShader from "./koi-mesh.wgsl";
import { vertexStride, type createSkeleton } from "./koi-rig";

// The koi's skin on WebGPU, through vgpu. Both koi share one device; each
// has its own canvas surface, ink texture and draw. The worker loads this
// file only where the browser has WebGPU, and keeps WebGL for the rest.

export type SkinBackend = {
  release(): void;
  resize(width: number, height: number): void;
  // Draws the rig's current palette and motion.
  draw(articulation: number): void;
  setTone(value: number): void;
  flush(): void;
};
type Rig = ReturnType<typeof createSkeleton>;

let shared: Promise<Gpu | undefined> | undefined;
const losses = new Set<() => void>();

// The pond's ink (pond-ink.ts) draws on the same device.
export function device() {
  shared ??= (async () => {
    if (!("gpu" in navigator)) return undefined;
    try {
      const gpu = await init({ powerPreference: "high-performance" });
      void gpu.lost.then(() => {
        shared = undefined;
        for (const lose of [...losses]) lose();
      });
      return gpu;
    } catch {
      return undefined;
    }
  })();
  return shared;
}

// Resolves to nothing, with the canvas untouched, where WebGPU is not
// available: the caller can still give that canvas to WebGL. After that
// point a failure throws, and the koi falls back to its film.
export async function makeGpuSkin(
  canvas: OffscreenCanvas,
  bitmap: ImageBitmap,
  rig: Rig,
  onLoss: () => void,
): Promise<SkinBackend | undefined> {
  const gpu = await device();
  if (!gpu) return undefined;
  const clear = [0, 0, 0, 0] as const;
  const out = surface(gpu, canvas, {
    size: [canvas.width, canvas.height],
    alphaMode: "premultiplied",
    clearColor: clear,
  });
  // copyExternalImageToTexture needs the render_attachment usage.
  const ink = texture(gpu, {
    kind: "2d",
    size: [bitmap.width, bitmap.height],
    format: "rgba8unorm",
    usage: ["texture_binding", "copy_dst", "render_attachment"],
  });
  gpu.gpu.queue.copyExternalImageToTexture(
    { source: bitmap },
    { texture: ink.gpu, premultipliedAlpha: true },
    [bitmap.width, bitmap.height],
  );
  const mesh = geometry(gpu, {
    buffers: [
      {
        data: rig.vertices,
        stride: vertexStride * 4,
        // By location: the build minifies the shader's input names.
        attributes: {
          texcoord: { format: "float32x2", location: 0 },
          anatomy: { format: "float32x4", location: 1 },
          frontFins: { format: "float32x4", location: 2 },
          rearFins: { format: "float32x4", location: 3 },
        },
      },
    ],
    indices: rig.indices,
  });
  // vgpu takes an array of vec4 as one value per element. These are views
  // of the rig's own arrays, made once: they always show the current pose.
  const quads = (flat: Float32Array) =>
    Array.from({ length: flat.length / 4 }, (_, i) =>
      flat.subarray(4 * i, 4 * i + 4),
    );
  const vertebrae = quads(rig.palette),
    motion = quads(rig.motion);
  const skin = draw(gpu, {
    shader: meshShader,
    geometry: mesh,
    blend: "premultiplied",
    set: {
      rig: {
        vertebrae,
        motion,
        proportions: [rig.aspect, 1 / rig.aspect, rig.tailDirection],
        articulation: 0,
        tone: 1,
      },
      ink,
      inkSampler: sampler(gpu, { magFilter: "linear", minFilter: "linear" }),
    },
  });
  // Build the pipeline now, so the first frame does not wait for it.
  await skin.compile(out);
  losses.add(onLoss);
  return {
    release() {
      losses.delete(onLoss);
      out.dispose();
      mesh.destroy();
      ink.destroy();
    },
    resize(width, height) {
      out.resize([width, height]);
    },
    draw(articulation) {
      skin.set({
        rig: { vertebrae, motion, articulation },
      });
      frame(gpu, (now) => now.pass({ target: out, clear }, skin));
    },
    setTone(value) {
      skin.set({ rig: { tone: value } });
    },
    flush() {},
  };
}
