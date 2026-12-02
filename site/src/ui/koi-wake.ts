import type { TailContact } from "./koi-skin-protocol";
import "./koi-wake.css";

// Two alternating impressions per fish let the last front dissipate in place.
// The short curl and the wider broken wave leave the tail at different times.
export function createWake(page: HTMLElement) {
  const impressions = Array.from({ length: 4 }, () => {
    const mark = document.createElement("i");
    mark.className = "koi-wake";
    mark.setAttribute("aria-hidden", "true");
    const eddy = document.createElement("i");
    const crest = document.createElement("i");
    eddy.className = "koi-wake-eddy";
    crest.className = "koi-wake-crest";
    mark.append(eddy, crest);
    page.prepend(mark);
    return {
      mark,
      eddy,
      crest,
      animations: [] as Animation[],
      fade: undefined as Animation | undefined,
    };
  });
  let next = 0;

  function release(
    fish: HTMLElement,
    contact: TailContact,
    returning: boolean,
  ) {
    const { u, v, du, dv } = contact;
    const shape = fish.querySelector<HTMLElement>(".koi-response");
    if (!shape) return false;
    const rect = shape.getBoundingClientRect();
    // The course on the fish, then any lead-in on the layer inside it.
    const course = new DOMMatrixReadOnly(getComputedStyle(fish).transform);
    const layer = fish.querySelector(".koi-lead");
    const lead = layer ? getComputedStyle(layer).transform : "none";
    const outer =
      lead === "none" ? course : course.multiply(new DOMMatrixReadOnly(lead));
    const inner = getComputedStyle(shape).transform;
    const m =
      inner === "none" ? outer : outer.multiply(new DOMMatrixReadOnly(inner));
    // The center of an affine-transformed rectangle is also the center of
    // its bounding box. This includes the extra response to a tap in the water.
    const width = shape.offsetWidth,
      height = shape.offsetHeight;
    const dx = (u - 0.5) * width,
      dy = (v - 0.5) * height;
    const x = rect.left + 0.5 * rect.width + m.a * dx + m.c * dy;
    const y = rect.top + 0.5 * rect.height + m.b * dx + m.d * dy;
    // Work in fish lengths/second. The long stroke sheds a larger vortex;
    // the returning ray leaves a fainter, counter-rotating trace.
    const lateral = (dv * height) / width;
    const speed = Math.hypot(du, lateral);
    if (speed < 0.055) return false;
    const strength = Math.min(1, speed / 0.82);
    const broad = Math.min(
      222,
      Math.max(43, (0.17 + strength * 0.39) * width * Math.hypot(m.a, m.b)),
    );
    if (
      x < -broad / 2 ||
      x > innerWidth + broad / 2 ||
      y < -broad / 2 ||
      y > innerHeight + broad / 2
    )
      return false;

    const bounds = page.getBoundingClientRect();
    const impression = impressions[next++ % impressions.length];
    const { mark, eddy, crest, animations } = impression;
    impression.fade?.cancel();
    impression.fade = undefined;
    animations.splice(0).forEach((wave) => wave.cancel());
    const aft = fish.dataset.fish === "gin" ? -1 : 1;
    const heading = Math.atan2(m.b, m.a) + (aft < 0 ? Math.PI : 0);
    const hand = aft * lateral < 0 ? -1 : 1;
    const driftX = 15 + (18 * aft * du) / speed;
    const driftY = (23 * Math.abs(lateral)) / speed;
    const duration = 950 + 860 * strength;
    const opacity = 0.31 + 0.3 * strength;
    mark.dataset.fishWake = fish.dataset.fish;
    mark.dataset.stroke = returning ? "return" : "push";
    mark.style.transform = `translate3d(${x - bounds.left}px, ${y - bounds.top}px, 0) rotate(${heading}rad) scale(${broad / 128}, ${(hand * broad) / 128})`;
    // The origin stays in page space. The released curl rolls outward in the
    // direction in which the tail displaced the water, as its front spreads.
    animations.push(
      eddy.animate(
        [
          {
            opacity: 0,
            transform: "translate(0, 0) rotate(-35deg) scale(.27)",
          },
          {
            opacity,
            transform: `translate(${driftX * 0.19}px, ${driftY * 0.17}px) rotate(-8deg) scale(.62)`,
            offset: 0.17,
          },
          {
            opacity: opacity * 0.66,
            transform: `translate(${driftX * 0.64}px, ${driftY * 0.68}px) rotate(41deg) scale(.94)`,
            offset: 0.52,
          },
          {
            opacity: 0,
            transform: `translate(${driftX}px, ${driftY}px) rotate(84deg) scale(1.17)`,
          },
        ],
        { duration: duration * 0.85, easing: "cubic-bezier(.24,.46,.44,1)" },
      ),
      crest.animate(
        [
          { opacity: 0, transform: "translate(0, 0) rotate(-8deg) scale(.20)" },
          {
            opacity: opacity * 0.91,
            transform: `translate(4px, 3px) rotate(-2deg) scale(.57)`,
            offset: 0.24,
          },
          {
            opacity: opacity * 0.47,
            transform: `translate(10px, 6px) rotate(5deg) scale(.94)`,
            offset: 0.56,
          },
          {
            opacity: 0,
            transform: `translate(${driftX * 0.5 + 7}px, ${driftY * 0.46}px) rotate(10deg) scale(1.19)`,
          },
        ],
        { duration, delay: 55, easing: "ease-out" },
      ),
    );
    return true;
  }

  function clear() {
    for (const impression of impressions) {
      impression.fade?.cancel();
      impression.fade = undefined;
      impression.animations.splice(0).forEach((wave) => wave.cancel());
    }
  }
  // Pausing lets the ink that is still in the water dissolve instead of
  // vanishing between two frames.
  function fade() {
    for (const impression of impressions) {
      if (impression.fade || !impression.animations.length) continue;
      const out = impression.mark.animate([{ opacity: 1 }, { opacity: 0 }], {
        duration: 700,
        easing: "cubic-bezier(.4, 0, .2, 1)",
        fill: "forwards",
      });
      impression.fade = out;
      out.onfinish = () => {
        if (impression.fade !== out) return;
        impression.animations.splice(0).forEach((wave) => wave.cancel());
        impression.fade = undefined;
        out.cancel();
      };
    }
  }
  return {
    release,
    clear,
    fade,
    dispose() {
      clear();
      impressions.forEach(({ mark }) => mark.remove());
    },
  };
}
