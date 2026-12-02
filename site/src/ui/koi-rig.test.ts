import { expect, test } from "bun:test";
import { boneCount, createRig, createSkeleton, tailTipUv } from "./koi-rig";
import {
  glideSpeed,
  strokePeriod,
  strokesPerPhrase,
  tailReleasePhase,
} from "./swim-rhythm";

function heading(palette: Float32Array, fraction: number) {
  const index = 4 * Math.round(fraction * (boneCount - 1));
  return Math.atan2(palette[index + 3], palette[index + 2]);
}

for (const fish of ["sumi", "gin"] as const) {
  test(
    fish + " repeats the baked swim without a jump in pose or direction",
    () => {
      const rig = createRig(fish, { loop: true });
      // Check both sides of the seam, including the fine fin rays and barbels.
      for (const time of [-1 / 60, 0, 1 / 60]) {
        rig.pose(time, 0);
        const firstLap = rig.positions.slice();
        rig.pose(time + strokePeriod[fish], 0);
        const error = rig.positions.reduce(
          (max, x, i) => Math.max(max, Math.abs(x - firstLap[i])),
          0,
        );
        expect(error).toBeLessThan(1e-6);
      }
    },
  );

  test(
    fish + " whips the tip across the water before the longer recovery",
    () => {
      const skeleton = createSkeleton(fish, { loop: true });
      const straight = new Float32Array(6);
      const tip = new Float32Array(2);
      const step = strokePeriod[fish] / 240;
      const kick: number[] = [],
        coast: number[] = [],
        positions: number[] = [];
      for (let frame = 0; frame <= 240; frame++) {
        const phase =
          skeleton.updatePose(frame * step, 0, 0, straight) % (2 * Math.PI);
        skeleton.writeTailTip(tip);
        const side = tip[1] * skeleton.aspect;
        if (frame > 0) {
          const speed = Math.abs(side - positions[frame - 1]) / step;
          if (Math.abs(phase - tailReleasePhase) < 0.17) kick.push(speed);
          if (phase > 3.45 && phase < 6) coast.push(speed);
        }
        positions.push(side);
      }
      const mean = (values: number[]) =>
        values.reduce((sum, x) => sum + x, 0) / values.length;
      expect(mean(kick)).toBeGreaterThan(2.6 * mean(coast));
      expect(Math.max(...positions) - Math.min(...positions)).toBeGreaterThan(
        0.35,
      );
    },
  );

  test(
    fish + " gains more forward speed on faster sweeps of its actual tail",
    () => {
      const skeleton = createSkeleton(fish);
      const straight = new Float32Array(6);
      const tip = new Float32Array(2);
      const hz = 60;
      const count = Math.ceil(strokePeriod[fish] * strokesPerPhrase * hz);
      let previous = 0;
      const speeds = Array.from({ length: count }, (_, i) => {
        skeleton.updatePose(i / hz, 0, 0, straight);
        skeleton.writeTailTip(tip);
        const side = tip[1] * skeleton.aspect;
        const speed = Math.abs(side - previous) * hz;
        previous = side;
        return speed;
      });
      const sweeps: { speed: number; gain: number }[] = [];
      for (let i = 10; i < count - 9; i++) {
        // Find the fastest part of each visible lateral stroke from the mesh,
        // independent of the phase used to calculate the forward motion.
        if (
          speeds[i] < 0.16 ||
          speeds[i] < Math.max(...speeds.slice(i - 9, i + 10))
        )
          continue;
        const t = (i - 0.5) / hz;
        const gain = glideSpeed(fish, t + 0.12) - glideSpeed(fish, t - 0.12);
        sweeps.push({ speed: speeds[i], gain });
      }
      expect(sweeps.length).toBeGreaterThan(23);
      expect(
        sweeps.filter(({ gain }) => gain > 0).length / sweeps.length,
      ).toBeGreaterThan(0.87);
      sweeps.sort((a, b) => a.speed - b.speed);
      const quarter = Math.floor(sweeps.length / 4);
      const sum = (items: typeof sweeps) =>
        items.reduce((total, item) => total + item.gain, 0);
      expect(sum(sweeps.slice(-quarter))).toBeGreaterThan(
        1.6 * sum(sweeps.slice(0, quarter)),
      );
    },
  );

  test(
    fish + " sheds its wake from the actual free ray on the skinned mesh",
    () => {
      const skeleton = createSkeleton(fish),
        rig = createRig(fish);
      const [u, v] = tailTipUv[fish];
      // The landmark lies on a vertical mesh edge, between two rendered vertices.
      const edge: number[] = [];
      for (let i = 0; i < rig.uv.length; i += 2) {
        if (rig.uv[i] === u) edge.push(i);
      }
      const j = edge.findIndex((i) => rig.uv[i + 1] >= v);
      const a = edge[j - 1],
        b = edge[j];
      const mix = (v - rig.uv[a + 1]) / (rig.uv[b + 1] - rig.uv[a + 1]);
      const out = new Float32Array(2);
      const bend = Float32Array.from([0.24, 0.08, -0.1, -0.31, -0.45, -0.5]);
      for (const t of [0.1, 1.74, 4.5]) {
        skeleton.updatePose(t, 0.6, 1, bend);
        rig.pose(t, 0.6, 1, bend);
        skeleton.writeTailTip(out);
        for (let axis = 0; axis < 2; axis++) {
          const actual =
            rig.positions[a + axis] * (1 - mix) + rig.positions[b + axis] * mix;
          expect(out[axis]).toBeCloseTo(actual, 6);
        }
      }
    },
  );

  test(fish + " carries the strong kick down the flank into the tail", () => {
    const skeleton = createSkeleton(fish, { loop: true });
    const straight = new Float32Array(6);
    const stations = [0.38, 0.54, 0.75];
    const peak = stations.map(() => ({ phase: 0, drop: 0, previous: 0 }));
    for (let frame = 0; frame <= 360; frame++) {
      const phase =
        skeleton.updatePose(
          (frame * strokePeriod[fish]) / 360,
          0,
          0,
          straight,
        ) %
        (2 * Math.PI);
      for (const [i, station] of stations.entries()) {
        const angle = heading(skeleton.palette, station);
        const sample = peak[i];
        const drop = sample.previous - angle;
        if (frame > 0 && phase > 1 && phase < 2.55 && drop > sample.drop) {
          sample.drop = drop;
          sample.phase = phase;
        }
        sample.previous = angle;
      }
    }
    expect(tailReleasePhase - peak[0].phase).toBeGreaterThan(0.65);
    expect(peak[1].phase - peak[0].phase).toBeGreaterThan(0.25);
    expect(peak[2].phase - peak[1].phase).toBeGreaterThan(0.25);
    expect(Math.abs(peak[2].phase - tailReleasePhase)).toBeLessThan(0.1);
  });

  test(fish + " sweeps its pectorals back and opens them on the glide", () => {
    const skeleton = createSkeleton(fish, { loop: true });
    const straight = new Float32Array(6);
    const kick = { span: 0, aft: 0, count: 0 };
    const glide = { span: 0, aft: 0, count: 0 };
    for (let frame = 0; frame < 240; frame++) {
      const phase =
        skeleton.updatePose(
          (frame * strokePeriod[fish]) / 240,
          0,
          0,
          straight,
        ) %
        (2 * Math.PI);
      const bursting = Math.abs(phase - tailReleasePhase) < 0.3;
      if (!bursting && (phase < 3.6 || phase > 6)) continue;
      const sample = bursting ? kick : glide;
      const fin = skeleton.motion;
      // The two fin levers sit on opposite sides of the shoulder.
      sample.span += (fin[4] + fin[5]) / 2;
      sample.aft += (skeleton.tailDirection * (fin[0] - fin[1])) / 2;
      sample.count++;
    }
    expect(glide.span / glide.count - kick.span / kick.count).toBeGreaterThan(
      0.2,
    );
    expect(kick.aft / kick.count - glide.aft / glide.count).toBeGreaterThan(
      0.3,
    );
  });

  test(fish + " turns its skull before its shoulder, fins and tail", () => {
    const skeleton = createSkeleton(fish);
    const stations = new Float32Array(6);
    const capture = () => {
      skeleton.updatePose(2, 0, 0, stations);
      return {
        snout: heading(skeleton.palette, 0),
        cheek: heading(skeleton.palette, 0.125),
        shoulder: heading(skeleton.palette, 0.4),
        tail: heading(skeleton.palette, 1),
        pectoral: skeleton.motion[4],
      };
    };
    const start = capture();
    stations[0] = 0.3;
    const lead = capture();
    expect(lead.snout - start.snout).toBeCloseTo(0.3, 5);
    expect(lead.cheek).toBeCloseTo(lead.snout, 5);
    expect(lead.shoulder).toBe(start.shoulder);
    expect(lead.pectoral).toBe(start.pectoral);
    expect(lead.tail).toBe(start.tail);

    stations[1] = 0.3;
    const follow = capture();
    expect(follow.shoulder - start.shoulder).toBeGreaterThan(0.15);
    expect(Math.abs(follow.pectoral - start.pectoral)).toBeGreaterThan(0.04);
    expect(follow.tail).toBe(start.tail);
    stations.fill(0.3);
    expect(capture().tail - start.tail).toBeCloseTo(0.3, 5);
  });

  test(fish + " keeps articulating the head on an open straight", () => {
    const skeleton = createSkeleton(fish, { loop: true });
    const straight = new Float32Array(6);
    for (const stations of [straight, undefined]) {
      const angles = Array.from({ length: 96 }, (_, frame) => {
        skeleton.updatePose((frame * strokePeriod[fish]) / 96, 0, 0, stations);
        return heading(skeleton.palette, 0.125);
      });
      const sweep = Math.max(...angles) - Math.min(...angles);
      expect(sweep).toBeGreaterThan(stations ? 0.17 : 0.34);
    }
  });

  test(
    fish + " carries a visible S through the flank even during a glide",
    () => {
      const skeleton = createSkeleton(fish);
      const samples = Math.ceil(3 * strokePeriod[fish] * 24);
      const flankAngles: number[] = [];
      let smallestSweep = Infinity;
      let opposed = 0;
      for (let frame = 0; frame < samples; frame++) {
        skeleton.updatePose(frame / 24, 0);
        const head = heading(skeleton.palette, 0.125);
        const flank = heading(skeleton.palette, 0.46) - head;
        const peduncle = heading(skeleton.palette, 0.875) - head;
        if (
          flank * peduncle < 0 &&
          Math.min(Math.abs(flank), Math.abs(peduncle)) > 0.07
        )
          opposed++;
        flankAngles.push(flank);
        if (flankAngles.length >= 30) {
          const window = flankAngles.slice(-30);
          smallestSweep = Math.min(
            smallestSweep,
            Math.max(...window) - Math.min(...window),
          );
        }
      }
      expect((smallestSweep * 180) / Math.PI).toBeGreaterThan(8);
      expect(opposed / samples).toBeGreaterThan(0.55);
    },
  );
}
