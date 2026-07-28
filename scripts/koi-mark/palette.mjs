// Yoru palette for the koi mark (site-only). Matches DESIGN.md tokens.
//
// Two fish grids share outline steel; body roles are per-fish in ROLES_A / ROLES_B.

const OUTLINE = { rgb: [65, 72, 104], label: "OUTLINE — yoru-steel (cross-theme)" };

/** @type {Record<string, { rgb: [number, number, number]; css?: string; label: string }>} */
export const ROLES_A = {
  ".": OUTLINE,
  "#": { rgb: [192, 202, 245], label: "BONE — kohaku body" },
  "=": { rgb: [169, 177, 214], label: "BONE_SHADE — fin / belly" },
  ":": { rgb: [122, 130, 160], label: "BONE_DEEP — gill fold" },
  p: { rgb: [230, 69, 83], label: "PATCH — blood-red markings" },
};

/** @type {Record<string, { rgb: [number, number, number]; css?: string; label: string }>} */
export const ROLES_B = {
  ".": OUTLINE,
  r: { rgb: [128, 32, 48], label: "LACQUER_DARK — fin / shadow" },
  R: { rgb: [204, 57, 71], label: "LACQUER — body" },
  e: {
    rgb: [203, 166, 247],
    css: "var(--accent, #cba6f7)",
    label: "ACCENT — sakura scale / fin tips",
  },
};

/** @type {Record<string, { rgb: [number, number, number]; css?: string; label: string }>} */
export const ROLES = { ...ROLES_A, ...ROLES_B };

export const VOID = [26, 27, 38]; // yoru-void

export const ROLE_CHARS = Object.keys(ROLES);
