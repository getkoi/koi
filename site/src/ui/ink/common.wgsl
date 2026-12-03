// The pond's ink: a small pressure-projected fluid solver, after the vgpu
// "Interactive Fluid" example (MIT). One channel of ink instead of coloured
// dye, no idle emitters: the water is still until the pointer stirs it.

export struct Grid {
  size: vec2u,
  dye_size: vec2u,
}

// One source stirring the water: the pointer or a koi. Positions are 0..1
// across the pond with +Y up; velocity is in those units a second. `ink` is
// how much ink the stroke lays and `push` how hard it moves the water; both
// are 0 while the source rests.
export struct Stroke {
  start: vec2f,
  end: vec2f,
  velocity: vec2f,
  ink: f32,
  push: f32,
}

// `aspect` is the pond's width over its height on screen.
export struct Stir {
  strokes: array<Stroke, 3>,
  aspect: f32,
}

export fn index_of(p: vec2i, size: vec2u) -> u32 {
  let q = clamp(p, vec2i(0), vec2i(size) - 1);
  return u32(q.y) * size.x + u32(q.x);
}

export fn cell_uv(p: vec2i, size: vec2u) -> vec2f {
  return (vec2f(p) + 0.5) / vec2f(size);
}

// How much of a stroke from a to b reaches p: round on screen.
export fn segment_weight(p: vec2f, a: vec2f, b: vec2f, radius_squared: f32, aspect: f32) -> f32 {
  let scale = vec2f(aspect, 1.0);
  let point = p * scale;
  let origin = a * scale;
  let delta = (b - a) * scale;
  let t = clamp(dot(point - origin, delta) / max(dot(delta, delta), 1e-7), 0.0, 1.0);
  let d = point - (origin + t * delta);
  return exp(-dot(d, d) / radius_squared);
}
