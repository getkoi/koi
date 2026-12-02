import { pivot as coursePivot } from "./swim-path";
import {
  bodyWavePhase,
  strokeEffort,
  strokePhase,
  tailImpulse,
} from "./swim-rhythm";

export type Species = "sumi" | "gin";

type Point = readonly [number, number];
// The longest free ray of each engraved tail, on the outer edge of the mesh.
export const tailTipUv = { sumi: [1, 72 / 290], gin: [0, 98 / 258] } as const;

type Fin = {
  base: readonly [Point, Point];
  tip: Point;
  kind: "pectoral" | "pelvic" | "dorsal" | "anal";
  phase: number;
};

// Landmarks on the two original engravings, measured in texture coordinates.
// The spine follows the ink through the peduncle and into the caudal fork.
const anatomy: Record<
  Species,
  { aspect: number; spine: Point[]; fins: Fin[] }
> = {
  sumi: {
    aspect: 290 / 960,
    spine: [
      [0, 0.235],
      [0.076, 0.306],
      [0.151, 0.386],
      [0.219, 0.476],
      [0.306, 0.551],
      [0.405, 0.615],
      [0.499, 0.622],
      [0.576, 0.548],
      [0.65, 0.424],
      [0.695, 0.334],
      [0.82, 0.31],
      [0.854, 0.325],
      [1, 0.32],
    ],
    fins: [
      {
        base: [
          [0.116, 0.56],
          [0.194, 0.68],
        ],
        tip: [0.231, 0.996],
        kind: "pectoral",
        phase: 0,
      },
      {
        base: [
          [0.187, 0.187],
          [0.272, 0.285],
        ],
        tip: [0.355, 0.05],
        kind: "pectoral",
        phase: 2.14,
      },
      {
        base: [
          [0.28, 0.355],
          [0.51, 0.49],
        ],
        tip: [0.446, 0.309],
        kind: "dorsal",
        phase: 1.31,
      },
      {
        base: [
          [0.319, 0.788],
          [0.414, 0.803],
        ],
        tip: [0.466, 0.893],
        kind: "pelvic",
        phase: 1.73,
      },
      {
        base: [
          [0.519, 0.746],
          [0.582, 0.693],
        ],
        tip: [0.562, 0.748],
        kind: "anal",
        phase: 2.34,
      },
      {
        base: [
          [0.535, 0.48],
          [0.595, 0.407],
        ],
        tip: [0.618, 0.343],
        kind: "dorsal",
        phase: 2.78,
      },
    ],
  },
  gin: {
    aspect: 258 / 960,
    spine: [
      [0, 0.585],
      [0.105, 0.623],
      [0.162, 0.645],
      [0.205, 0.558],
      [0.268, 0.65],
      [0.33, 0.661],
      [0.409, 0.65],
      [0.518, 0.585],
      [0.633, 0.508],
      [0.747, 0.434],
      [0.847, 0.393],
      [0.936, 0.403],
      [1, 0.403],
    ],
    fins: [
      {
        base: [
          [0.854, 0.589],
          [0.738, 0.641],
        ],
        tip: [0.659, 0.974],
        kind: "pectoral",
        phase: 0.75,
      },
      {
        base: [
          [0.847, 0.18],
          [0.729, 0.2],
        ],
        tip: [0.675, 0.084],
        kind: "pectoral",
        phase: 3.2,
      },
      {
        base: [
          [0.741, 0.263],
          [0.461, 0.515],
        ],
        tip: [0.603, 0.142],
        kind: "dorsal",
        phase: 1.64,
      },
      {
        base: [
          [0.618, 0.69],
          [0.52, 0.704],
        ],
        tip: [0.462, 0.948],
        kind: "pelvic",
        phase: 2.5,
      },
      {
        base: [
          [0.435, 0.732],
          [0.388, 0.756],
        ],
        tip: [0.354, 0.816],
        kind: "anal",
        phase: 2.92,
      },
      {
        base: [
          [0.502, 0.351],
          [0.428, 0.473],
        ],
        tip: [0.401, 0.499],
        kind: "dorsal",
        phase: 3.15,
      },
    ],
  },
};

const columns = 72;
const rows = 30;
const stride = columns + 1;
const vertexCount = stride * (rows + 1);
export const boneCount = 25;
export const vertexStride = 14;

const unit = (value: number) => Math.max(0, Math.min(1, value));
function smooth(value: number) {
  const t = unit(value);
  return t * t * (3 - 2 * t);
}
function spineAt(points: Point[], u: number) {
  let i = 1;
  while (i < points.length - 1 && u > points[i][0]) i++;
  const [x0, y0] = points[i - 1],
    [x1, y1] = points[i];
  return y0 + (y1 - y0) * unit((u - x0) / (x1 - x0));
}

function courseHeading(stations: Float32Array, fraction: number) {
  const along = fraction * (stations.length - 1);
  const left = Math.floor(along);
  const from = stations[left] ?? 0;
  const to = stations[left + 1] ?? from;
  return from + (to - from) * (along - left);
}

function finAttachment(fin: Fin, u: number, v: number) {
  const [a, b] = fin.base;
  const rootAt = (x: number) =>
    a[1] + (b[1] - a[1]) * smooth((x - a[0]) / (b[0] - a[0]));
  const tipDepth = fin.tip[1] - rootAt(fin.tip[0]);
  const depth = (v - rootAt(u)) / tipDepth;
  if (depth <= 0 || depth >= 3) return 0;
  const rootX = (a[0] + b[0]) * 0.5;
  const fanX = rootX + (fin.tip[0] - rootX) * unit(depth);
  const width = 0.078 + 0.5 * Math.abs(a[0] - b[0]);
  const lateral = (u - fanX) / width;
  // A smooth envelope across the ray fan keeps its interior coherent.
  // The signed lever vanishes at the hinge and grows towards the free edge.
  return (
    tipDepth *
    Math.min(1.22, depth) *
    Math.exp(-lateral * lateral) *
    smooth(3 - depth)
  );
}

// UV, anatomy and fin lever arms stay with the engraved vertices on the GPU.
// The small palette of affine transforms is the only spatial data that moves.
export function createSkeleton(species: Species, { loop = false } = {}) {
  const { aspect, spine, fins } = anatomy[species];
  const tailDirection = species === "sumi" ? 1 : -1;
  const noseDistance = (u: number) => (tailDirection === 1 ? u : 1 - u);
  const uv = new Float32Array(vertexCount * 2);
  const indices = new Uint16Array(columns * rows * 6);
  const vertices = new Float32Array(vertexCount * vertexStride);
  const palette = new Float32Array(boneCount * 4);
  const motion = new Float32Array(20);
  const restX = new Float32Array(boneCount),
    restY = new Float32Array(boneCount);
  const boneX = new Float32Array(boneCount),
    boneY = new Float32Array(boneCount);
  const swing = new Float32Array(boneCount);
  const follow = new Float32Array(boneCount);
  const tailFlex = new Float32Array(boneCount);
  const waveOffset = new Float32Array(boneCount);
  const strikeArm = new Float32Array(boneCount);
  for (let i = 0; i < boneCount; i++) {
    const t = i / (boneCount - 1);
    restX[i] = noseDistance(t);
    restY[i] = spineAt(spine, restX[i]) * aspect;
    // The deep flank starts the stroke behind the gill plate. Its leverage
    // tapers into the thinner peduncle, which carries the stroke to the fork.
    const shoulder = smooth((t - 0.16) / 0.32);
    const flank = shoulder * (1 - smooth((t - 0.54) / 0.42));
    // The eyes, jaws and gill cover yaw as one. The next vertebrae take
    // up that turn progressively; a literal neck hinge would crease the print.
    const behindSkull = unit((t - 0.15) / 0.85);
    follow[i] = (1.05 * behindSkull * behindSkull) / (0.05 + behindSkull);
    const cranialStroke = 0.155 * (1 - smooth((t - 0.18) / 0.28));
    tailFlex[i] = smooth((t - 0.49) / 0.48);
    strikeArm[i] = 0.16 * flank + 0.35 * tailFlex[i];
    // Overlapping bends let the flank point back into the water while
    // the caudal fan is still finishing its previous sweep.
    waveOffset[i] =
      0.38 * smooth((t - 0.18) / 0.23) * (1 - smooth((t - 0.51) / 0.27)) +
      0.7 * tailFlex[i];
    swing[i] =
      cranialStroke +
      0.34 * flank +
      shoulder * 0.71 * Math.pow(t, 1.45) +
      0.22 * tailFlex[i];
  }
  let index = 0;
  for (let y = 0; y <= rows; y++) {
    for (let x = 0; x <= columns; x++) {
      const j = y * stride + x,
        u = x / columns,
        v = y / rows;
      uv[j * 2] = u;
      uv[j * 2 + 1] = v;
      const s = noseDistance(u),
        spineY = spineAt(spine, u);
      const base = j * vertexStride;
      const keel = (v - spineY) * aspect;
      const caudal = smooth((s - 0.67) / 0.33);
      const muzzleY = species === "sumi" ? 0.24 : 0.41;
      vertices[base] = u;
      vertices[base + 1] = v;
      // Anatomy: barbel, gill expansion, caudal reach and caudal ray fan.
      vertices[base + 2] =
        smooth(1 - s / 0.083) *
        Math.tanh((v - muzzleY) * 8) *
        smooth((Math.abs(v - muzzleY) - 0.045) / 0.16);
      vertices[base + 3] =
        keel *
        Math.exp(
          -Math.pow((s - 0.16) / 0.067, 2) - Math.pow((v - spineY) / 0.27, 2),
        );
      vertices[base + 4] = caudal;
      vertices[base + 5] = caudal * keel;
      // Four front fin levers, two rear fin levers, tail lobe and spine index.
      for (let k = 0; k < fins.length; k++)
        vertices[base + 6 + k] = finAttachment(fins[k], u, v) * aspect;
      vertices[base + 12] = smooth(0.5 + (v - spineY) * 3.6);
      vertices[base + 13] = s * (boneCount - 1);
      if (x === columns || y === rows) continue;
      indices[index++] = j;
      indices[index++] = j + 1;
      indices[index++] = j + stride;
      indices[index++] = j + stride;
      indices[index++] = j + 1;
      indices[index++] = j + stride + 1;
    }
  }

  // The head travels along the spline. Turning the rest of the body about
  // this cranial anchor keeps the nose from skidding sideways on tight bends.
  const anchorX = coursePivot[species].x;
  const anchorY = coursePivot[species].y * aspect;
  const anchorStation = noseDistance(anchorX) * (boneCount - 1);
  const pivot = Math.floor(anchorStation);
  const anchorMix = anchorStation - pivot;
  function atAnchor(offset: number) {
    const i = 4 * pivot + offset;
    return palette[i] + anchorMix * (palette[i + 4] - palette[i]);
  }
  function updatePose(
    seconds: number,
    turn: number,
    pulse = 0,
    stations?: Float32Array,
  ) {
    const phrase = strokePhase(species, seconds, loop);
    const drive = strokeEffort(phrase);
    const drift = loop
      ? 0
      : Math.sin(seconds * 0.23 + (species === "sumi" ? 0.5 : 2.7));
    // A low, continuous travelling wave survives the glide. Its crest
    // reaches the opposite flank before the tail finishes the last sweep.
    const phase = bodyWavePhase(phrase);
    const waveNumber = 7.1 + 0.22 * drift;
    const tailEffort = strokeEffort(phrase - 1.23);
    const kick = tailImpulse(phrase);
    // A tight turn already bends the spine. Leave room for the inside gill
    // and pectoral rays while the flank continues to alternate.
    const strokeRoom = 1 - 0.4 * turn * turn;
    // A baked fish has no live heading history. Run a slow, closed turn
    // through the same stations, relative to the heading of the whole print.
    const intention = phrase - 0.4 + 0.36 * Math.sin(phrase - 0.9);
    const filmHeading = 0.88 * Math.sin(intention - 0.87);
    for (let i = 0; i < boneCount; i++) {
      const s = i / (boneCount - 1);
      const strokeStation = Math.max(0.15, s);
      const localDrive = strokeEffort(phrase - 1.23 * strokeStation);
      const flex = tailFlex[i];
      // A pressure stroke enters behind the gills and reaches the narrow
      // stalk at release. The light fan then flexes on its rays.
      const transfer = phrase + 2.3 * Math.max(0, 0.74 - strokeStation);
      const whip = tailImpulse(transfer + 0.2) - tailImpulse(transfer - 0.2);

      const effort =
        strokeRoom *
        (0.52 +
          (0.31 + 0.04 * drift) * localDrive +
          0.07 * pulse +
          0.15 * flex * kick);
      // The near-side beat compresses in a turn; the far side sweeps longer.
      const wave = phase - waveNumber * strokeStation + waveOffset[i];
      // The narrow tail stalk loads first, snaps through the middle of its
      // stroke, then releases the flexible fan into a longer recovery.
      const beat =
        wave +
        0.22 * turn * strokeStation * Math.cos(wave) +
        0.35 * flex * kick * Math.sin(wave);
      const recoil =
        0.08 * (1 - localDrive) * Math.sin(phrase + 0.7 - 2.6 * strokeStation);
      let steer;
      if (stations) {
        // The head samples water ahead of the shoulder. The caudal fork follows
        // tangents the head has already crossed. Keep the muzzle and skull together.
        steer = courseHeading(stations, follow[i]);
      } else {
        steer =
          0.205 * (Math.sin(intention - 1.75 * follow[i]) - filmHeading) +
          (0.025 + 0.26 * follow[i] * follow[i]) * turn;
      }
      const angle =
        steer +
        strikeArm[i] * whip +
        swing[i] *
          (effort * (Math.sin(beat) + 0.035 * Math.sin(2 * beat - 0.55)) +
            recoil);
      palette[4 * i + 2] = Math.cos(angle);
      palette[4 * i + 3] = Math.sin(angle);
    }
    boneX[pivot] = restX[pivot];
    boneY[pivot] = restY[pivot];
    for (let i = pivot + 1; i < boneCount; i++) placeBone(i, i - 1);
    for (let i = pivot - 1; i >= 0; i--) placeBone(i, i + 1);
    for (let i = 0; i < boneCount; i++) {
      const k = 4 * i,
        c = palette[k + 2],
        sn = palette[k + 3];
      palette[k] = boneX[i] - c * restX[i] + sn * restY[i];
      palette[k + 1] = boneY[i] - sn * restX[i] - c * restY[i];
    }
    // The course's pivot falls between two palette entries. Correct the
    // interpolated transform at exactly the same point as the compositor.
    const c = atAnchor(2),
      sn = atAnchor(3);
    const fixX = anchorX - (atAnchor(0) + c * anchorX - sn * anchorY);
    const fixY = anchorY - (atAnchor(1) + sn * anchorX + c * anchorY);
    for (let k = 0; k < palette.length; k += 4) {
      palette[k] += fixX;
      palette[k + 1] += fixY;
    }
    // A pectoral can feather the water throughout a coast. Its recovery is
    // longer than the push, and the far fin adjusts at a different moment.
    // The broad pectoral blades lay back during the burst and open into
    // the glide. The inside blade stays wider to guide an incipient turn.
    const tuck = 0.85 * kick + 0.15 * tailImpulse(phrase - 0.55);
    const paddle = phrase + 0.42 * Math.sin(phrase - 0.85) + 0.22 * drift;
    // When a turn reaches the shoulder, the inside pectoral opens to brake;
    // the pelvic pair responds to the turn farther back along the flank.
    const midHeading = stations ? courseHeading(stations, 0.4) : 0;
    const pectoralTurn = stations
      ? Math.tanh(3.5 * (midHeading - courseHeading(stations, 0.2)))
      : Math.sin(intention - 0.45) * 0.38;
    const pelvicTurn = stations
      ? Math.tanh(3.5 * (courseHeading(stations, 0.6) - midHeading))
      : Math.sin(intention - 0.95) * 0.38;
    for (let k = 0; k < fins.length; k++) {
      const { kind, base, tip, phase: offset } = fins[k];
      const scull = kind === "pectoral" || kind === "pelvic";
      const cycle = scull
        ? paddle +
          offset +
          0.29 * Math.sin(phrase + offset) +
          0.12 * drift * Math.sin(offset)
        : phase + offset - 0.9;
      const side = Math.sign(tip[1] - base[0][1]);
      const stroke = Math.sin(cycle) + 0.08 * Math.sin(2 * cycle - 0.5);
      const power = kind === "pectoral" ? 0.61 : kind === "pelvic" ? 0.4 : 0.3;
      const reach = scull ? 0.84 - 0.22 * drive : 0.46 + 0.42 * tailEffort;
      // The inside pectoral cups the water while the outside fin takes a
      // longer stroke. The engravings face opposite ways on the page.
      const finTurn = kind === "pectoral" ? pectoralTurn : pelvicTurn;
      const inside = scull
        ? tailDirection * side * (0.32 * turn + 0.68 * finTurn)
        : 0;
      const sweep =
        -tailDirection *
        side *
        power *
        (reach * stroke * (1 - 0.14 * inside) + 0.1 * inside);
      const spread =
        (scull ? 0.32 : 0.17) * reach * (Math.cos(cycle - 0.5) - 0.2);
      const pectoral = kind === "pectoral";
      motion[k < 4 ? k : k + 4] =
        sweep + (pectoral ? 0.42 * tailDirection * side * tuck : 0);
      motion[k < 4 ? k + 4 : k + 6] =
        spread + 0.2 * inside + (pectoral ? 0.095 - 0.25 * tuck : 0);
    }
    // The light tips still follow the water once the tail has relaxed.
    const finMotion = 0.45 + 0.56 * tailEffort + 0.86 * kick + 0.16 * pulse;
    const rays = phase - waveNumber - 0.4;
    const recovery = tailImpulse(phrase - 0.63);
    motion[12] = 0.0038 * Math.sin(2 * phrase + 0.6) + 0.0016 * Math.sin(phase);
    motion[13] = 0.043 * Math.sin(2 * phrase + 0.18 * Math.sin(phrase) + 0.3);
    // The two free lobes catch water at different angles. Their rays fan
    // open under load, fold as the stalk reverses, then spread for the glide.
    motion[14] = -tailDirection * finMotion * Math.sin(rays - 0.76);
    motion[15] = -tailDirection * finMotion * Math.sin(rays - 1.55);
    motion[16] = 0.12 * Math.cos(rays - 0.83) + 0.24 * kick - 0.2 * recovery;
    return phrase;
  }

  function placeBone(i: number, neighbor: number) {
    const dx = restX[i] - restX[neighbor],
      dy = restY[i] - restY[neighbor];
    // Integrate the tangent halfway along each short vertebra.
    const c = 0.5 * (palette[4 * i + 2] + palette[4 * neighbor + 2]);
    const sn = 0.5 * (palette[4 * i + 3] + palette[4 * neighbor + 3]);
    boneX[i] = boneX[neighbor] + c * dx - sn * dy;
    boneY[i] = boneY[neighbor] + sn * dx + c * dy;
  }
  function writeVertex(j: number, out: Float32Array, offset: number) {
    const v = j * vertexStride;
    const caudal = vertices[v + 4],
      lobe = vertices[v + 12];
    let x = vertices[v] + vertices[v + 2] * motion[12];
    let y = vertices[v + 1] * aspect + vertices[v + 3] * motion[13];
    for (let k = 0; k < 4; k++) {
      x += vertices[v + 6 + k] * motion[k];
      y += vertices[v + 6 + k] * motion[4 + k];
    }
    x += vertices[v + 10] * motion[8] + vertices[v + 11] * motion[9];
    y += vertices[v + 10] * motion[10] + vertices[v + 11] * motion[11];
    const lobeDelta = motion[15] - motion[14];
    x += caudal * tailDirection * 0.009 * (lobe - 0.5) * lobeDelta;
    y +=
      vertices[v + 5] * motion[16] +
      caudal * 0.016 * (motion[14] + lobeDelta * lobe);
    const station = vertices[v + 13];
    const left = Math.min(boneCount - 2, Math.floor(station));
    const k = 4 * left,
      t = station - left;
    const tx = palette[k] + (palette[k + 4] - palette[k]) * t;
    const ty = palette[k + 1] + (palette[k + 5] - palette[k + 1]) * t;
    const c = palette[k + 2] + (palette[k + 6] - palette[k + 2]) * t;
    const sn = palette[k + 3] + (palette[k + 7] - palette[k + 3]) * t;
    out[offset] = tx + c * x - sn * y;
    out[offset + 1] = (ty + sn * x + c * y) / aspect;
  }

  const tip = tailTipUv[species];
  const tipRow = tip[1] * rows;
  const tipVertex = Math.floor(tipRow) * stride + tip[0] * columns;
  const tipMix = tipRow - Math.floor(tipRow);
  const edge = new Float32Array(4);
  function writeTailTip(out: Float32Array, offset = 0) {
    // Interpolate the two skinned edge vertices exactly as the rasterizer
    // does. No texture readback or full CPU skinning in the animation loop.
    writeVertex(tipVertex, edge, 0);
    writeVertex(tipVertex + stride, edge, 2);
    out[offset] = edge[0] + (edge[2] - edge[0]) * tipMix;
    out[offset + 1] = edge[1] + (edge[3] - edge[1]) * tipMix;
  }

  return {
    uv,
    indices,
    vertices,
    palette,
    motion,
    aspect,
    tailDirection,
    updatePose,
    writeVertex,
    writeTailTip,
  };
}

// The offline atlas rasterizer skins the same vertices and palette as WebGL.
export function createRig(species: Species, options: { loop?: boolean } = {}) {
  const skeleton = createSkeleton(species, options);
  const { uv, indices } = skeleton;
  const positions = new Float32Array(uv.length);
  function pose(
    seconds: number,
    turn: number,
    pulse = 0,
    stations?: Float32Array,
  ) {
    skeleton.updatePose(seconds, turn, pulse, stations);
    for (let j = 0; j < vertexCount; j++) {
      skeleton.writeVertex(j, positions, 2 * j);
    }
  }
  pose(0, 0);
  return { uv, indices, positions, pose, writeTailTip: skeleton.writeTailTip };
}
