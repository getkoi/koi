import { expect, test } from "bun:test";
import { leadDuration, leadOffset, type Affine } from "./swim-lead";

// translate(x, y) rotate(turn) scale(size), as CSS composes it.
const pose = (x: number, y: number, turn: number, size = 1): Affine => ({
  a: size * Math.cos(turn),
  b: size * Math.sin(turn),
  c: -size * Math.sin(turn),
  d: size * Math.cos(turn),
  e: x,
  f: y,
});
const multiply = (m: Affine, n: Affine): Affine => ({
  a: m.a * n.a + m.c * n.b,
  b: m.b * n.a + m.d * n.b,
  c: m.a * n.c + m.c * n.d,
  d: m.b * n.c + m.d * n.d,
  e: m.a * n.e + m.c * n.f + m.e,
  f: m.b * n.e + m.d * n.f + m.f,
});
const expectPose = (actual: Affine, expected: Affine) => {
  for (const key of ["a", "b", "c", "d", "e", "f"] as const)
    expect(actual[key]).toBeCloseTo(expected[key], 6);
};

test("the course followed by the lead-in reproduces the pose on screen", () => {
  // The printed still, rotated in place, and a course that starts far away.
  const shown = pose(0, 0, (-16 * Math.PI) / 180);
  const course = pose(-483, 14, -1.44, 0.86);
  const lead = leadOffset(shown, course)!;
  expectPose(
    multiply(course, pose(lead.x, lead.y, lead.turn, lead.size)),
    shown,
  );
});

test("the lead layer inside the fish shows the pose on screen", () => {
  // The fish (course) and its lead layer share a box and a transform origin,
  // so the page sees origin · course · origin⁻¹ · origin · lead · origin⁻¹.
  const origin = pose(272 * 0.44, 82 * 0.52, 0);
  const back = pose(-origin.e, -origin.f, 0);
  const around = (m: Affine) => multiply(multiply(origin, m), back);
  const shown = pose(30, -12, 0.4, 0.92);
  const course = pose(-210, 64, -1.1, 0.88);
  const lead = leadOffset(shown, course)!;
  expectPose(
    multiply(
      around(course),
      around(pose(lead.x, lead.y, lead.turn, lead.size)),
    ),
    around(shown),
  );
});

test("a reflow shift keeps the fish where it was on the page", () => {
  // The pool moved by (-120, 40): the transform origin moved with it, so the
  // new transform must move the fish back by (120, -40) to stay in place.
  const shown = pose(355, -146, 0.1, 0.95);
  const course = pose(340, -160, 0.2, 0.95);
  const shift = { x: 120, y: -40 };
  const lead = leadOffset(shown, course, shift)!;
  expectPose(
    multiply(course, pose(lead.x, lead.y, lead.turn, lead.size)),
    pose(355 + 120, -146 - 40, 0.1, 0.95),
  );
});

test("a resized fish keeps the size it was shown at", () => {
  // The box shrank from 544px to 435px wide: scale the shown pose back up.
  const shown = pose(10, 20, 0.3, 0.9);
  const course = pose(-40, 60, 0.1, 0.9);
  const grown = 544 / 435;
  const lead = leadOffset(shown, course, { x: 5, y: -3 }, grown)!;
  expectPose(
    multiply(course, pose(lead.x, lead.y, lead.turn, lead.size)),
    multiply(pose(15, 17, 0.3, 0.9), pose(0, 0, 0, grown)),
  );
});

test("a lead-in over its own course is the identity", () => {
  const course = pose(12, -7, 2.9, 0.8);
  const lead = leadOffset(course, course)!;
  expect(lead.x).toBeCloseTo(0, 9);
  expect(lead.y).toBeCloseTo(0, 9);
  expect(lead.turn).toBeCloseTo(0, 9);
  expect(lead.size).toBeCloseTo(1, 9);
});

test("a far lead-in drifts slowly enough to stay within the swim", () => {
  const near = { x: 4, y: 0, turn: 0, size: 1 };
  expect(leadDuration(near, 200)).toBe(1800);
  const far = { x: 450, y: 0, turn: 0.5, size: 1 };
  const duration = leadDuration(far, 200);
  // Peak speed of the easing, in px per 60 fps frame, stays under 2.5.
  const distance = 450 + 0.5 * 200;
  expect((2.63 * distance * (1000 / 60)) / duration).toBeLessThanOrEqual(2.5);
});

test("a degenerate course has no lead-in", () => {
  expect(leadOffset(pose(0, 0, 0), pose(0, 0, 0, 0))).toBeUndefined();
});
