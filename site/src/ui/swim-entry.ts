type Point = { x: number; y: number };
type View = { top: number; bottom: number; left: number; right: number };

const pose =
  /translate3d\(([-.\d]+)px,([-.\d]+)px,0\) rotate\([-.\d]+deg\) scale\(([-.\d]+)\)/;

// Where on its course a koi should start so that it swims into view from
// outside the screen: the last moment before the course's start at which the
// whole fish was beyond the viewport. From there it enters along its own
// route and reaches the place it would otherwise have started from.
// `origin` is the fish's pivot on the page, which the keyframes move;
// `reach` is how far the leading part of the body extends from the pivot at
// full size.
// Returns a fraction of the lap, or undefined when the course starts out of
// view or never leaves it.
export function entryProgress(
  travel: Keyframe[],
  origin: Point,
  reach: number,
  view: View,
) {
  const hidden = (frame: Keyframe) => {
    const match = pose.exec(String(frame.transform));
    if (!match) return undefined;
    const x = origin.x + Number(match[1]),
      y = origin.y + Number(match[2]),
      r = reach * Number(match[3]);
    return (
      y - r > view.bottom ||
      y + r < view.top ||
      x - r > view.right ||
      x + r < view.left
    );
  };
  if (travel.length < 2 || hidden(travel[0]) !== false) return undefined;
  for (let i = travel.length - 2; i > 0; i--)
    if (hidden(travel[i])) return i / (travel.length - 1);
  return undefined;
}
