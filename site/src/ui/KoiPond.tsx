import { useEffect, useRef, useState } from "react";
import type { Language } from "../lib/site";
import { Icon } from "./Icon";
import { swimCurrent, ripple } from "./river-motion";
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

export function WaterControls({ lang }: { lang: Language }) {
  const controls = useRef<HTMLDivElement>(null);
  const current = useRef<ReturnType<typeof swimCurrent> | null>(null);
  const [mounted, setMounted] = useState(false);
  const [enabled, setEnabled] = useState(false);
  const pt = lang === "pt";
  useEffect(() => {
    const page = controls.current!.closest<HTMLElement>(".river-landing")!;
    current.current = swimCurrent(page);
    const motion = matchMedia("(prefers-reduced-motion: reduce)");
    const connection = (
      navigator as Navigator & { connection?: { saveData?: boolean } }
    ).connection;
    const preference = () =>
      setEnabled(!motion.matches && !connection?.saveData);
    preference();
    setMounted(true);
    motion.addEventListener("change", preference);
    return () => {
      motion.removeEventListener("change", preference);
      current.current?.dispose();
      current.current = null;
    };
  }, []);
  useEffect(() => {
    current.current?.setSwimming(enabled);
  }, [enabled]);
  const label = enabled
    ? pt
      ? "Pausar as carpas"
      : "Pause the koi"
    : pt
      ? "Animar as carpas"
      : "Animate the koi";
  return (
    <div className="water-controls" ref={controls}>
      {mounted && (
        <>
          <button
            type="button"
            disabled={!enabled}
            onClick={() => {
              const root =
                controls.current!.closest<HTMLElement>(".river-landing")!;
              const visibleCenter = (selector: string) =>
                [...root.querySelectorAll<HTMLElement>(selector)]
                  .map((el) => el.getBoundingClientRect())
                  .filter(
                    (r) =>
                      r.top + r.height / 2 > 0 &&
                      r.top + r.height / 2 < innerHeight,
                  )
                  .sort(
                    (a, b) =>
                      Math.abs(a.top + a.height / 2 - innerHeight / 2) -
                      Math.abs(b.top + b.height / 2 - innerHeight / 2),
                  )[0];
              const nearest =
                visibleCenter(".river-fish") ??
                visibleCenter(".water-space") ??
                controls.current!.getBoundingClientRect();
              ripple(
                root,
                nearest.left + nearest.width / 2,
                nearest.top + nearest.height / 2,
              );
            }}
          >
            <Icon name="ripple" size={16} />
            {pt ? "Tocar na água" : "Touch the water"}
          </button>
          <button
            type="button"
            aria-label={label}
            title={label}
            onClick={() => setEnabled(!enabled)}
          >
            <Icon name={enabled ? "pause" : "play"} size={15} />
          </button>
        </>
      )}
    </div>
  );
}
