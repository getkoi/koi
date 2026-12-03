import type { Fish } from "./swim-path";

// Fractions of the source image. With the snout leading a turn, the tail can
// swing well beyond the original print. The straight film has a smaller sweep.
export const skinPadding = { x: 0.06, y: 1.7 } as const;
export const filmPadding = { x: 0.06, y: 0.56 } as const;

// How bright the koi prints in each scheme. The dark page takes a dimmer ink;
// pond.css gives the still and the film the same value as a filter.
export const koiTone = { light: 1, dark: 0.83 } as const;

export const filmGrid = { columns: 8, rows: 12 } as const;

export type SkinCommand =
  | {
      type: "mount";
      fish: Fish;
      canvas: OffscreenCanvas;
      bitmap: ImageBitmap;
      width: number;
      height: number;
    }
  | { type: "size"; fish: Fish; width: number; height: number }
  | { type: "visible"; fish: Fish; visible: boolean }
  | { type: "flow"; elapsed: number; startedAt: number | null }
  | {
      type: "course";
      fish: Fish;
      duration: number;
      offset: number;
      turns: Float32Array;
      spineAngles: Float32Array;
    }
  | { type: "pulse"; fish: Fish; strength: number }
  | { type: "tone"; fish: Fish; tone: number }
  // The ink the pointer stirs into the water (pond-ink.ts), WebGPU only.
  | { type: "ink"; canvas: OffscreenCanvas; width: number; height: number }
  | { type: "ink-size"; width: number; height: number }
  | { type: "ink-dark"; dark: boolean }
  // Where something that stirs the water is on the pond, 0..1 across it
  // with +Y up: source 0 is the pointer, 1 and 2 are the koi's tails.
  | { type: "stir"; source: number; x: number; y: number };

// Position and velocity of a free tail ray in normalized image coordinates.
export type TailContact = { u: number; v: number; du: number; dv: number };

// Which engine draws the koi: WebGPU through vgpu, or the WebGL program.
export type SkinEngine = "webgpu" | "webgl";

export type SkinEvent =
  | { type: "ready"; fish: Fish; engine: SkinEngine }
  | { type: "fallback"; fish: Fish }
  | { type: "wake"; fish: Fish; contact: TailContact; returning: boolean };
