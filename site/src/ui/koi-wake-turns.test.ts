import { expect, test } from "bun:test";
import { createTurnWake } from "./koi-wake-turns";
import { spineStations } from "./swim-path";

const turns = 12;
const frames = turns * 10;
const duration = frames * 1000;
function course(startFrame = 0) {
  const angles = new Float32Array((frames + 1) * spineStations);
  for (let i = 0; i <= frames; i++) {
    const frame = (i + startFrame) % frames;
    const side = Math.floor(frame / 10) % 2 === 0 ? 1 : -1;
    const within = frame % 10;
    angles[i * spineStations] = within >= 1 && within <= 8 ? side * 0.32 : 0;
  }
  return angles;
}

function disturbed(seed: number) {
  const wake = createTurnWake(seed);
  wake.setCourse(course(), duration, 0);
  const selected: number[] = [];
  for (let turn = 0; turn < turns * 3; turn++) {
    const t = turn * 10000;
    expect(wake.allows(t, false)).toBe(false);
    expect(wake.allows(t + 1100, true)).toBe(false);
    const push = wake.allows(t + 2000, false);
    if (push) selected.push(turn);
    expect(wake.allows(t + 3200, true)).toBe(push);
    expect(wake.allows(t + 3250, true)).toBe(false);
    expect(wake.allows(t + 7200, false)).toBe(false);
    expect(wake.allows(t + 9400, false)).toBe(false);
  }
  return selected;
}

test("only one tail beat in an occasional bend can leave a pair of eddies", () => {
  const selected = disturbed(42);
  expect(selected.length).toBeGreaterThan(8);
  expect(selected.length).toBeLessThan(17);
  for (let i = 1; i < selected.length; i++) {
    const gap = selected[i] - selected[i - 1];
    expect(gap).toBeGreaterThanOrEqual(2);
    expect(gap).toBeLessThanOrEqual(4);
  }
  expect(disturbed(194)).not.toEqual(selected);
  expect(selected.filter((t) => t < turns)).not.toEqual(
    selected.filter((t) => t >= turns && t < 2 * turns).map((t) => t - turns),
  );
});

test("a turn crossing the lap seam stays one maneuver; visibility can cancel its return", () => {
  // Put the seam halfway through the final turn.
  const wake = createTurnWake(42);
  wake.setCourse(course(5), duration * 2, 0);
  let selected = false;
  for (let lap = 1; lap <= 12; lap++) {
    const seam = lap * duration * 2;
    if (!wake.allows(seam - 7000, false)) continue;
    selected = true;
    wake.clearStroke();
    expect(wake.allows(seam - 5800, true)).toBe(false);
    expect(wake.allows(seam + 6400, false)).toBe(false);
  }
  expect(selected).toBe(true);
});
