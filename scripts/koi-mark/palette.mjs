// Yoru palette for the koi mark (site-only). Matches DESIGN.md tokens.
//
// Two fish grids share outline steel; body roles are per-fish in ROLES_A / ROLES_B.

const OUTLINE = { rgb: [64, 72, 88], label: "OUTLINE — yoru-steel (cross-theme)" };

/** @type {Record<string, { rgb: [number, number, number]; css?: string; label: string }>} */
export const ROLES_A = {
  ".": OUTLINE,
  "#": { rgb: [203, 197, 236], label: "BONE — kohaku body" },
  "=": { rgb: [171, 166, 198], label: "BONE_SHADE — fin / belly" },
  ":": { rgb: [122, 120, 145], label: "BONE_DEEP — gill fold" },
  p: { rgb: [223, 74, 93], label: "PATCH — blood-red markings" },
};

/** @type {Record<string, { rgb: [number, number, number]; css?: string; label: string }>} */
export const ROLES_B = {
  ".": OUTLINE,
  r: { rgb: [128, 32, 48], label: "LACQUER_DARK — fin / shadow" },
  R: { rgb: [204, 57, 71], label: "LACQUER — body" },
  e: {
    rgb: [210, 170, 247],
    css: "var(--accent, #d2aaf7)",
    label: "ACCENT — sakura scale / fin tips",
  },
};

/** @type {Record<string, { rgb: [number, number, number]; css?: string; label: string }>} */
export const ROLES = { ...ROLES_A, ...ROLES_B };

export const VOID = [19, 26, 42]; // yoru-void

export const ROLE_CHARS = Object.keys(ROLES);
