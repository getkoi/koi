import { spineStations } from "./swim-path";

type Bend = { start: number; end: number };

// Use the change of heading across the gills. It measures the curve of the
// route itself, so a tail wag on a straight cannot disturb the surface.
function findBends(angles: Float32Array, duration: number) {
  const frames = angles.length / spineStations - 1;
  const bendAt = (frame: number) => {
    const i = frame * spineStations;
    return angles[i] - angles[i + 2];
  };
  // Read the loop from its straightest stretch so a turn straddling the
  // course seam keeps its identity on both sides of the seam.
  let seam = 0;
  for (let i = 1; i < frames; i++) {
    if (Math.abs(bendAt(i)) < Math.abs(bendAt(seam))) seam = i;
  }
  const step = duration / frames;
  const bends: Bend[] = [];
  let direction = 0,
    start = 0,
    peak = 0;
  for (let i = 0; i <= frames; i++) {
    const bend = i < frames ? bendAt((seam + i) % frames) : 0;
    const side = Math.abs(bend) >= 0.16 ? Math.sign(bend) : 0;
    if (side !== direction) {
      if (peak >= 0.23 && (i - start) * step >= 900)
        bends.push({ start: start * step, end: i * step });
      start = i;
      peak = 0;
      direction = side;
    }
    if (side) peak = Math.max(peak, Math.abs(bend));
  }
  return { bends, seam: seam * step };
}

// Draw a new interval for each selected maneuver and each pass through it.
function drawGap(turn: number, seed: number) {
  const bits = Math.imul(turn ^ seed, 0x9e3779b1);
  const hash = Math.imul(bits ^ (bits >>> 16), 0x85ebca6b);
  return ((hash ^ (hash >>> 13)) >>> 0) % 3;
}

export function createTurnWake(seed: number) {
  let bends: Bend[] = [];
  let duration = 0,
    origin = 0;
  let lastTurn: number | undefined;
  let quietTurns: number | undefined;
  let lastPush = -Infinity,
    pendingReturn = false;
  return {
    setCourse(angles: Float32Array, lap: number, offset: number) {
      const course = findBends(angles, lap);
      bends = course.bends;
      duration = lap;
      origin = offset - course.seam;
      pendingReturn = false;
    },
    clearStroke() {
      pendingReturn = false;
    },
    allows(time: number, returning: boolean) {
      if (!bends.length) return false;
      const pos = time + origin;
      const lap = Math.floor(pos / duration);
      const within = pos - lap * duration;
      const i = bends.findIndex((b) => within >= b.start && within < b.end);
      const turn = lap * bends.length + i;
      if (returning) {
        const paired =
          pendingReturn &&
          i >= 0 &&
          turn === lastTurn &&
          time - lastPush < 3000;
        pendingReturn = false;
        return paired;
      }
      pendingReturn = false;
      if (i < 0 || turn === lastTurn) return false;
      lastTurn = turn;
      // Count distinct bends with a visible power stroke. A long turn can
      // contain many kicks, and a short bend can pass between two kicks.
      quietTurns ??= drawGap(turn, seed);
      if (quietTurns > 0) {
        quietTurns--;
        return false;
      }
      if (time - lastPush < 8000) return false;
      quietTurns = 1 + drawGap(turn, seed);
      lastPush = time;
      pendingReturn = true;
      return true;
    },
  };
}
