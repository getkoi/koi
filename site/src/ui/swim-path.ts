import {
  glideSpeed,
  strokePeriod,
  strokesPerPhrase,
  wavesPerStroke,
} from "./swim-rhythm";

// Position the path at the base of the gill plate. The printed snout can
// pivot about this point while the shoulder is still entering a turn.
export const pivot = {
  sumi: { x: 0.145, y: 0.38 },
  gin: { x: 0.85, y: 0.393 },
} as const;
export type Fish = keyof typeof pivot;
export type Place = "spring" | "bank" | "ford" | "reeds" | "mouth";
export type Pool = { x: number; y: number; width: number; height: number };
type Point = { x: number; y: number };
type Sample = Point & { s: number; heading: number };

export const spineStations = 6;
const fullTurn = 2 * Math.PI;
// The sumi engraving's skull points slightly up and left in its resting pose.
export const skullAxis = {
  sumi: (-163.2 * Math.PI) / 180,
  gin: (0.8 * Math.PI) / 180,
};

function randomStream(seed: number) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let bits = Math.imul(state ^ (state >>> 15), state | 1);
    bits ^= bits + Math.imul(bits ^ (bits >>> 7), bits | 61);
    return ((bits ^ (bits >>> 14)) >>> 0) / 4294967296;
  };
}

// The koi keep to the cove at the top of the page, between the spring and
// `floor` (the lowest line the route may mark). A visit alternates meanders
// through the cove with wide, calm rounds of its whole shore. The two fish
// approach from opposite banks.
function itinerary(
  fish: Fish,
  pools: Record<Place, Pool>,
  width: number,
  bodyWidth: number,
  seed: number,
  floor = pools.bank.y + pools.bank.height * 0.5,
) {
  const random = randomStream(
    seed ^ (fish === "sumi" ? 0xb784cdd9 : 0x6b4b626b),
  );
  const between = (low: number, high: number) => low + (high - low) * random();
  const home = fish === "sumi" ? pools.spring : pools.bank;
  const headStation = Math.min(pivot[fish].x, 1 - pivot[fish].x);
  const homeU =
    (fish === "sumi" ? home.x / width : 1 - home.x / width) -
    ((0.5 - headStation) * bodyWidth) / width;
  const bay = pools.bank.y - pools.spring.y;
  const top = Math.max(20, pools.spring.y - pools.spring.height * 0.36);
  // The fish swings wide of the marks it follows: keep them a quarter of
  // its length above the floor.
  const bed = floor - bodyWidth * 0.25;
  const points: Point[] = [];
  function mark(u: number, y: number) {
    const fraction = clamp(u, 0.055, 0.945);
    points.push({
      x: width * (fish === "sumi" ? fraction : 1 - fraction),
      y: Math.max(top, Math.min(bed, y)),
    });
  }
  // Every itinerary ends on a round: after that long, gentle run the fish
  // is back on the same line it started the lap on.
  const trips =
    fish === "sumi"
      ? ["surface", "round", "surface", "round"]
      : ["surface", "surface", "round", "surface", "surface", "round"];
  const homeX = clamp(homeU + between(-0.04, 0.04), 0.39, 0.68);
  const departure = home.y + between(-0.1, 0.1) * home.height;
  let crossCurrent = (seed % 2 === 0) === (fish === "sumi");
  for (const trip of trips) {
    mark(homeX, departure);
    const inclination = fish === "sumi" ? 1 : -1;
    mark(
      homeX - between(0.14, 0.22),
      departure + inclination * bay * between(0.045, 0.14),
    );
    if (trip === "surface") {
      // Gin rises past the spring as Sumi descends toward the bank. Both
      // change sides of the page before turning back into the current.
      const shore = between(0.09, 0.22);
      const reach =
        bay * (fish === "sumi" ? between(0.98, 1.33) : between(0.86, 1.04));
      const bank = (x: number, along: number) =>
        mark(x, departure + inclination * reach * along);
      if (crossCurrent) {
        // Cross the cove on a diagonal, round the far bank and come back
        // through it on the other diagonal. Give each turn a different radius.
        const middle = between(0.42, 0.57);
        const depth = between(0.43, 0.58);
        bank(shore, 0.24);
        bank(middle - 0.06, depth - 0.04);
        bank(between(0.81, 0.9), depth + 0.19);
        bank(between(0.76, 0.87), 0.99);
        bank(between(0.38, 0.55), 1.12);
        bank(shore, 0.93);
        bank(shore + 0.02, depth + 0.18);
        bank(middle + 0.04, depth - 0.02);
        bank(between(0.8, 0.9), 0.29);
      } else {
        bank(shore + between(0.02, 0.15), between(0.25, 0.49));
        bank(shore, 0.82);
        bank(between(0.32, 0.52), 1);
        bank(between(0.63, 0.81), between(0.56, 0.83));
        bank(between(0.86, 0.93), between(0.24, 0.36));
      }
      crossCurrent = !crossCurrent;
      mark(0.91, departure - inclination * bay * 0.04);
      mark(0.81, departure - inclination * bay * 0.14);
    } else {
      // Out along the home shore, round the far end of the cove and back
      // along the other side, on a slightly different oval each time.
      const far = fish === "sumi" ? bed : top;
      const depth = (far - departure) * between(0.86, 1);
      const narrow = between(0, 0.05);
      mark(0.24 + narrow, departure + depth * between(0.16, 0.24));
      mark(0.13 + narrow, departure + depth * between(0.5, 0.6));
      mark(0.24 + narrow, departure + depth * between(0.88, 0.94));
      mark(between(0.45, 0.55), departure + depth);
      mark(0.76 - narrow, departure + depth * between(0.88, 0.94));
      mark(0.88 - narrow, departure + depth * between(0.5, 0.6));
      mark(0.9 - narrow, departure + depth * between(0.2, 0.28));
      mark(0.92, departure + bay * 0.32);
      mark(0.85, departure + (fish === "sumi" ? -0.05 : 0.12) * bay);
    }
  }
  return points;
}

const distance = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);
const radiansToDegrees = 180 / Math.PI;
const clamp = (x: number, low: number, high: number) =>
  Math.min(high, Math.max(low, x));
function angleDifference(angle: number) {
  return angle - fullTurn * Math.round(angle / fullTurn);
}

// A periodic cubic B-spline keeps the tangent and curvature continuous as a
// fish passes from one stretch of water into the next.
function waterway(points: Point[], minimumSteps = 16) {
  const count = points.length;
  const first = points[0],
    previous = points[count - 1],
    next = points[1];
  const firstHeading = Math.atan2(next.y - previous.y, next.x - previous.x);
  const samples: Sample[] = [
    {
      x: (previous.x + 4 * first.x + next.x) / 6,
      y: (previous.y + 4 * first.y + next.y) / 6,
      s: 0,
      heading: firstHeading,
    },
  ];
  let lastHeading = firstHeading;
  let length = 0;
  for (let i = 0; i < count; i++) {
    const a = points[(i + count - 1) % count],
      b = points[i];
    const c = points[(i + 1) % count],
      d = points[(i + 2) % count];
    const steps = Math.max(minimumSteps, Math.ceil(distance(b, c) / 9));
    for (let step = 1; step <= steps; step++) {
      const t = step / steps,
        u = 1 - t,
        t2 = t * t,
        t3 = t2 * t;
      const w0 = (u * u * u) / 6,
        w1 = (3 * t3 - 6 * t2 + 4) / 6;
      const w2 = (-3 * t3 + 3 * t2 + 3 * t + 1) / 6,
        w3 = t3 / 6;
      const x = w0 * a.x + w1 * b.x + w2 * c.x + w3 * d.x;
      const y = w0 * a.y + w1 * b.y + w2 * c.y + w3 * d.y;
      length += distance(samples[samples.length - 1], { x, y });
      // The analytic derivative gives the fish its real direction of travel
      // even between unevenly spaced route markers.
      const dx =
        u * u * (b.x - a.x) + (1 + 2 * u * t) * (c.x - b.x) + t2 * (d.x - c.x);
      const dy =
        u * u * (b.y - a.y) + (1 + 2 * u * t) * (c.y - b.y) + t2 * (d.y - c.y);
      lastHeading += angleDifference(Math.atan2(dy, dx) - lastHeading);
      samples.push({ x, y, s: length, heading: lastHeading });
    }
  }
  function at(s: number) {
    const wanted = ((s % length) + length) % length;
    let low = 0,
      high = samples.length - 1;
    while (high - low > 1) {
      const mid = (low + high) >>> 1;
      if (samples[mid].s <= wanted) low = mid;
      else high = mid;
    }
    const a = samples[low],
      b = samples[high],
      t = (wanted - a.s) / Math.max(0.0001, b.s - a.s);
    return {
      x: a.x + (b.x - a.x) * t,
      y: a.y + (b.y - a.y) * t,
      heading: a.heading + (b.heading - a.heading) * t,
    };
  }
  return { at, length };
}

// Follow a moving point of water a little ahead of the snout. A koi has a
// finite turning radius even where two waypoints happen to form a hairpin.
// Integrate this once, then fit the result by arc length for the compositor.
function followCurrent(
  guide: ReturnType<typeof waterway>,
  bodyWidth: number,
  fish: Fish,
  seed: number,
) {
  const steps = Math.max(64, Math.ceil(guide.length / (bodyWidth * 0.032)));
  const step = guide.length / steps;
  const radius = bodyWidth * 0.78;
  const lead = bodyWidth * 0.7;
  const random = randomStream(
    seed ^ (fish === "sumi" ? 0x99d129f7 : 0x165667b1),
  );
  const sweeps = Math.max(
    1,
    Math.round(guide.length / (bodyWidth * (1.12 + 0.34 * random()))),
  );
  const longerSweeps = Math.max(1, Math.round(sweeps * 0.57));
  const phase = fullTurn * random();
  const slowerPhase = fullTurn * random();
  let { x, y, heading } = guide.at(0);
  const points: Point[] = [];
  // Settle for one circuit, keep the second, and run a little into a third.
  // In the tight water of the cove the fish does not always come back to
  // exactly the line it left on, so the start of the kept circuit is eased
  // from where the third one continues: the lap closes on itself.
  const overlap = Math.min(steps >> 1, Math.ceil((bodyWidth * 2.4) / step));
  const onward: Point[] = [];
  for (let i = 0; i < steps * 2 + overlap; i++) {
    if (i >= steps * 2) onward.push({ x, y });
    else if (i >= steps) points.push({ x, y });
    const along = (i % steps) * step + lead;
    const target = guide.at(along);
    // Pick a slightly different line through each reach. Offsetting the
    // actual waypoints makes the fish swim into each turn it looks toward.
    // Whole cycles meet at the seam, including the changing sweep spacing.
    const lap = (fullTurn * along) / guide.length;
    const broadSweep = Math.sin(lap * longerSweeps + slowerPhase);
    const side =
      bodyWidth *
      (0.076 * Math.sin(lap * sweeps + phase + 0.7 * broadSweep) +
        0.036 * broadSweep);
    const dx = target.x - Math.sin(target.heading) * side - x,
      dy = target.y + Math.cos(target.heading) * side - y;
    const range = Math.hypot(dx, dy);
    const stride = step * clamp(range / lead, 0.6, 1.45);
    const error = angleDifference(Math.atan2(dy, dx) - heading);
    const yaw = (stride / radius) * Math.tanh((2.1 * radius * error) / lead);
    x += stride * Math.cos(heading + 0.5 * yaw);
    y += stride * Math.sin(heading + 0.5 * yaw);
    heading += yaw;
  }
  for (const [i, next] of onward.entries()) {
    const t = i / overlap,
      keep = t * t * (3 - 2 * t);
    points[i] = {
      x: next.x + (points[i].x - next.x) * keep,
      y: next.y + (points[i].y - next.y) * keep,
    };
  }
  return waterway(points, 2);
}

// Now and then a fish that has to turn about in the cove loses the water it
// was following and circles far outside it. Such a course is drawn again
// with another seed; the one that strays least is kept.
function courseWithin(
  fish: Fish,
  pools: Record<Place, Pool>,
  pageWidth: number,
  bodyWidth: number,
  seed: number,
  floor = pools.bank.y + pools.bank.height * 0.5,
) {
  const lowest = floor + bodyWidth * 0.3,
    highest = pools.spring.y - pools.spring.height * 0.36 - bodyWidth * 0.5;
  let best: ReturnType<typeof waterway> | undefined,
    least = Infinity;
  for (let attempt = 0; attempt < 6; attempt++) {
    const draw = (seed + attempt * 0x9e3779b9) >>> 0;
    const guide = waterway(
      itinerary(fish, pools, pageWidth, bodyWidth, draw, floor),
    );
    const course = followCurrent(guide, bodyWidth, fish, draw);
    let astray = 0;
    const checks = Math.ceil(course.length / (bodyWidth * 0.1));
    for (let i = 0; i < checks; i++) {
      const { y } = course.at((course.length * i) / checks);
      astray = Math.max(astray, y - lowest, highest - y);
    }
    if (astray < least) {
      least = astray;
      best = course;
    }
    if (astray <= 0) break;
  }
  return best!;
}

export function planSwim(
  fish: Fish,
  pools: Record<Place, Pool>,
  pageWidth: number,
  bodyWidth: number,
  bodyHeight: number,
  seed = 0,
  clock?: { seconds: number; progress: number },
  // The lowest line on the page the route may mark.
  floor?: number,
) {
  const { at, length } = courseWithin(
    fish,
    pools,
    pageWidth,
    bodyWidth,
    seed,
    floor,
  );
  const home = pools[fish === "sumi" ? "spring" : "bank"];
  const pivotX = home.x + (pivot[fish].x - 0.5) * bodyWidth;
  const pivotY = home.y + (pivot[fish].y - 0.5) * bodyHeight;
  // The trunk carries three waves down the fish in a stroke cycle. Give
  // each wave room to carry the fish forward, at every screen size.
  const stride = fish === "sumi" ? 0.4 : 0.42;
  const speed = (bodyWidth * wavesPerStroke * stride) / strokePeriod[fish];
  const cruiseSeconds = length / speed;
  const phraseSeconds = strokePeriod[fish] * strokesPerPhrase;
  // Even a short waterway keeps the same clock as the fins. If necessary
  // swim it more than once before the animation repeats.
  const phrases = Math.max(1, Math.round(cruiseSeconds / phraseSeconds));
  const lapSeconds = phrases * phraseSeconds;
  const laps = Math.max(1, Math.round(lapSeconds / cruiseSeconds));
  const duration = lapSeconds * 1000;
  // Keep several compositor keyframes across the acceleration of a single kick.
  const steps = Math.max(4, Math.ceil(duration / 125));
  const travel: Keyframe[] = [];
  const turns = new Float32Array(steps + 1);
  const spineAngles = new Float32Array((steps + 1) * spineStations);
  const distances = new Float64Array(steps + 1);
  // Resizing keeps the existing route position and the current tail beat.
  const clockOffset = clock ? clock.seconds - clock.progress * lapSeconds : 0;
  let previousSpeed = glideSpeed(fish, clockOffset);
  for (let i = 1; i <= steps; i++) {
    const time = (lapSeconds * i) / steps;
    const pace = glideSpeed(fish, time + clockOffset);
    distances[i] = distances[i - 1] + (previousSpeed + pace) * 0.5;
    previousSpeed = pace;
  }
  let last = 0;
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const s = length * laps * (distances[i] / distances[steps]);
    const p = at(s);
    const depth = clamp(
      (p.y - home.y) / Math.max(1, pools.mouth.y - home.y),
      0,
      1,
    );
    const scale = 1 - 0.3 * depth * depth * (3 - 2 * depth);
    const reach = bodyWidth * scale;
    // The gill plate follows the current while the skull sights the next
    // stretch. Each section aft then receives that same heading in order.
    const angle = last + angleDifference(p.heading - skullAxis[fish] - last);
    last = angle;
    for (let joint = 0; joint < spineStations; joint++) {
      const axial = joint / (spineStations - 1);
      const offset = (0.22 - axial) * reach;
      const local = angleDifference(at(s + offset).heading - p.heading);
      const limit = 0.35 + 0.47 * Math.min(1, 2 * axial);
      const index = i * spineStations + joint;
      let bearing = limit * Math.tanh(local / limit);
      if (joint > 0) {
        // Spread tight hairpins along the spine instead of hinging at a fin.
        const previous = spineAngles[index - 1];
        const bend = bearing - previous;
        const softBend = 0.28;
        if (Math.abs(bend) > softBend) {
          const extra = 0.15 * Math.tanh((Math.abs(bend) - softBend) / 0.15);
          bearing = previous + Math.sign(bend) * (softBend + extra);
        }
      }
      spineAngles[index] = bearing;
    }
    turns[i] = Math.tanh(spineAngles[(i + 1) * spineStations - 1] / 0.45);
    travel.push({
      offset: t,
      transform: `translate3d(${(p.x - pivotX).toFixed(2)}px,${(p.y - pivotY).toFixed(2)}px,0) rotate(${(angle * radiansToDegrees).toFixed(2)}deg) scale(${scale.toFixed(4)})`,
    });
  }
  return { duration, travel, turns, spineAngles };
}
