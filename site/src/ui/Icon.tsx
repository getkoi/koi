const strokes = {
  pause: "M8 5v14M16 5v14",
  play: "m7 4 12 8-12 8z",
  ripple:
    "M10 7c0-1 2-4 2-4s2 3 2 4a2 2 0 1 1-4 0ZM7 12c-2 2 1 4 5 4s7-2 5-4M4 14c-4 3 0 7 8 7s12-4 8-7",
  arrow: "M4 12h15m-6-6 6 6-6 6",
  external: "M6 18 18 6M7 6h11v11",
  menu: "M3 7h18M3 12h18M3 17h18",
  terminal: "m4 6 5 5-5 5m8 1h7",
  copy: "M8 8h12v13H8zM16 8V3H3v13h5",
  check: "m4 12 5 5L20 6",
  book: "M12 5v15M3 4c4-1 7 0 9 2 2-2 5-3 9-2v14c-3-1-6 0-9 2-3-2-6-3-9-2Z",
  down: "m6 9 6 6 6-6",
  globe:
    "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM3 12h18M12 3a15 15 0 0 1 0 18 15 15 0 0 1 0-18Z",
  folder: "M3 6h7l2 2h9v11H3z",
  coffee:
    "M3 7h13v6a6 6 0 0 1-6 6H9a6 6 0 0 1-6-6Zm13 1h2a3 3 0 1 1 0 6h-2M2 22h18M6 2v2m5-2v2",
  search: "M16 10a6 6 0 1 1-12 0 6 6 0 1 1 12 0Zm-1 5 6 6",
  branch:
    "M8 3v14m9-12v2c0 5-9 2-9 8M10 4a2 2 0 1 1-4 0 2 2 0 1 1 4 0Zm0 15a2 2 0 1 1-4 0 2 2 0 1 1 4 0ZM19 4a2 2 0 1 1-4 0 2 2 0 1 1 4 0Z",
};
export function Icon({
  name,
  size = 18,
}: {
  name: keyof typeof strokes;
  size?: number;
}) {
  return (
    <svg
      aria-hidden="true"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.65"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={strokes[name]} />
    </svg>
  );
}
