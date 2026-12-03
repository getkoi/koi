import { useEffect, useRef } from "react";
import { swimCurrent } from "./river-motion";
import { pivot, type Fish, type Place } from "./swim-path";
import "./pond.css";

export function WaterSpace({ place, fish }: { place: Place; fish?: Fish }) {
  return (
    <div
      className={"water-space water-" + place}
      data-water={place}
      aria-hidden="true"
    >
      {fish && (
        <div
          className={"river-fish fish-" + fish}
          data-fish={fish}
          style={{
            transformOrigin: `${pivot[fish].x * 100}% ${pivot[fish].y * 100}%`,
          }}
        >
          {/* The lead-in moves this layer, the course moves the fish: each
              element runs one transform animation, so both stay on the
              compositor. Same box and origin as the fish. */}
          <div
            className="koi-lead"
            style={{
              transformOrigin: `${pivot[fish].x * 100}% ${pivot[fish].y * 100}%`,
            }}
          >
            <div className="koi-response">
              <img
                className="koi-still"
                src={"/art/pond/" + fish + "-480.webp"}
                srcSet={`/art/pond/${fish}-480.webp 480w, /art/pond/${fish}-960.webp 960w`}
                sizes={
                  fish === "sumi"
                    ? "(max-width: 42rem) 51vw, (max-width: 80rem) 42vw, 544px"
                    : "(max-width: 42rem) 58vw, (max-width: 80rem) 34vw, 416px"
                }
                fetchPriority={fish === "sumi" ? "high" : "auto"}
                width="960"
                height={fish === "sumi" ? 290 : 258}
                alt=""
              />
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

// Starts the pond's current for the landing it sits in. The koi swim unless
// the reader asked for reduced motion or Save-Data; there is nothing to press.
export function WaterCurrent() {
  const anchor = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const page = anchor.current!.closest<HTMLElement>(".river-landing")!;
    const current = swimCurrent(page);
    const motion = matchMedia("(prefers-reduced-motion: reduce)");
    const connection = (
      navigator as Navigator & { connection?: { saveData?: boolean } }
    ).connection;
    const preference = () =>
      current.setSwimming(!motion.matches && !connection?.saveData);
    preference();
    motion.addEventListener("change", preference);
    return () => {
      motion.removeEventListener("change", preference);
      current.dispose();
    };
  }, []);
  return <span ref={anchor} hidden />;
}
