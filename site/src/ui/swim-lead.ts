// A 2D affine transform in CSS matrix order: x' = a·x + c·y + e, y' = b·x + d·y + f.
export type Affine = {
  a: number;
  b: number;
  c: number;
  d: number;
  e: number;
  f: number;
};

// The offset that carries a fish from the pose on screen into a new course
// without a jump. It animates a layer inside the fish with the fish's box
// and transform origin, so it applies after the course, in the fish's own
// frame: the course followed by this offset reproduces the pose that was on
// screen (course · offset = shown). A separate element keeps both transform
// animations compositable; `composite: "add"` on the fish would not.
// When the page reflows, `shift` is how far the transform origin moved and
// `grown` how much the fish's box was scaled (old width over new width); the
// offset absorbs both, so the fish stays where and as large as the reader
// last saw it.
export function leadOffset(
  shown: Affine,
  course: Affine,
  shift = { x: 0, y: 0 },
  grown = 1,
) {
  const det = course.a * course.d - course.b * course.c;
  if (!det) return undefined;
  // course⁻¹ · translate(shift) · shown · scale(grown)
  const e = shown.e + shift.x - course.e,
    f = shown.f + shift.y - course.f;
  const a = (grown * (course.d * shown.a - course.c * shown.b)) / det,
    b = (grown * (course.a * shown.b - course.b * shown.a)) / det,
    x = (course.d * e - course.c * f) / det,
    y = (course.a * f - course.b * e) / det;
  const turn = Math.atan2(b, a),
    size = Math.hypot(a, b);
  if (![turn, size, x, y].every(Number.isFinite) || !size) return undefined;
  return { x, y, turn, size };
}

export const leadEasing = "cubic-bezier(.45, 0, .25, 1)";
// The steepest slope of leadEasing: its peak speed over its average.
const leadPeak = 2.63;
// Fastest the lead-in may add to the swim, in px per 60 fps frame. The swim
// itself moves up to about 3 px a frame; together they stay within 6.
const leadSpeed = 2.5 / (1000 / 60);

// Long enough that the drift never outruns the swim: a far start takes a
// slow, long drift instead of a dash. `reach` is roughly how far the body
// extends from the pivot, the radius a turn sweeps.
export function leadDuration({ x, y, turn, size }: Lead, reach: number) {
  const distance =
    Math.hypot(x, y) + Math.abs(turn) * reach + Math.abs(size - 1) * reach;
  return Math.max(1800, (leadPeak * distance) / leadSpeed);
}

export function leadFrames({ x, y, turn, size }: Lead): Keyframe[] {
  return [
    {
      transform: `translate(${x}px, ${y}px) rotate(${turn}rad) scale(${size})`,
    },
    { transform: "translate(0px, 0px) rotate(0rad) scale(1)" },
  ];
}

export type Lead = NonNullable<ReturnType<typeof leadOffset>>;
