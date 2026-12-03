import { index_of } from "./common.wgsl";

struct Display {
  output_size: vec2f,
  dye_size: vec2u,
  // 0 on the light page (dark ink), 1 on the dark page (pale ink).
  tone: f32,
  strength: f32,
}
@group(0) @binding(0) var<uniform> config: Display;
@group(0) @binding(1) var<storage, read> dye: array<f32>;

fn sample_dye(p: vec2f) -> f32 {
  let size = config.dye_size;
  let grid = clamp(p * vec2f(size) - 0.5, vec2f(0), vec2f(size) - 1.0);
  let cell = vec2i(floor(grid));
  let f = fract(grid);
  let bottom = mix(dye[index_of(cell, size)], dye[index_of(cell + vec2i(1, 0), size)], f.x);
  let top = mix(dye[index_of(cell + vec2i(0, 1), size)], dye[index_of(cell + vec2i(1, 1), size)], f.x);
  return mix(bottom, top, f.y);
}

@fragment
fn fragment_main(@builtin(position) position: vec4f) -> @location(0) vec4f {
  var uv = position.xy / config.output_size;
  // Fragment coordinates start at the top; the solver's +Y points up.
  uv.y = 1.0 - uv.y;
  let density = sample_dye(uv);
  // The ink has no edge: it thins out toward the pond's sides.
  let side = smoothstep(0.0, 0.06, uv.x) * smoothstep(0.0, 0.06, 1.0 - uv.x)
    * smoothstep(0.0, 0.08, uv.y) * smoothstep(0.0, 0.05, 1.0 - uv.y);
  let alpha = config.strength * side * (1.0 - exp(-density * 1.6));
  let ink = mix(vec3f(0.07, 0.07, 0.075), vec3f(0.93, 0.93, 0.92), config.tone);
  // Premultiplied, like the canvas.
  return vec4f(ink * alpha, alpha);
}
