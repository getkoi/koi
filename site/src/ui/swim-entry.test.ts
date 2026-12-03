import { expect, test } from "vitest";
import { entryProgress } from "./swim-entry";

const frame = (x: number, y: number, scale = 1): Keyframe => ({
  transform: `translate3d(${x.toFixed(2)}px,${y.toFixed(2)}px,0) rotate(0.00deg) scale(${scale.toFixed(4)})`,
});
const view = { top: 0, bottom: 800, left: 0, right: 1200 };
const origin = { x: 600, y: 300 };

test("a koi starts at the last moment it was wholly below the screen", () => {
  // Down the page and back: out of view in the middle of the lap.
  const ys = [0, 300, 700, 1200, 700, 620, 300, 0];
  const travel = ys.map((y) => frame(0, y));
  // Frame 4 (y = 1000 on the page) is the last one a 150px body is hidden at.
  expect(entryProgress(travel, origin, 150, view)).toBeCloseTo(4 / 7);
});

test("a smaller fish deep in the pond counts with its own reach", () => {
  const travel = [frame(0, 0), frame(0, 620, 0.5), frame(0, 620), frame(0, 0)];
  // At half size the body ends above y = 800 + 0: 920 - 100 > 800, hidden.
  expect(entryProgress(travel, origin, 200, view)).toBeCloseTo(1 / 3);
});

test("no entry when the course starts out of view or never leaves it", () => {
  const inView = [0, 100, 200, 100, 0].map((y) => frame(0, y));
  expect(entryProgress(inView, origin, 150, view)).toBeUndefined();
  const away = [2000, 2100, 0, 2000].map((y) => frame(0, y));
  expect(entryProgress(away, origin, 150, view)).toBeUndefined();
});
