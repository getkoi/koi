type IdleWindow = Window & {
  requestIdleCallback?: (
    callback: () => void,
    options?: { timeout: number },
  ) => number;
  cancelIdleCallback?: (handle: number) => void;
};

// Run optional work once the page has loaded, painted, and gone quiet.
// Safari has no requestIdleCallback, so it gets a short timer instead.
export function whenSettled(callback: () => void, timeout = 1500) {
  const view = window as IdleWindow;
  let cancelled = false,
    frame = 0,
    timer = 0,
    idle = 0;
  const run = () => {
    if (!cancelled) callback();
  };
  const quiet = () => {
    if (view.requestIdleCallback)
      idle = view.requestIdleCallback(run, { timeout });
    else timer = window.setTimeout(run, 180);
  };
  // A task queued from a frame callback runs after that frame is painted.
  const painted = () => {
    frame = requestAnimationFrame(() => {
      timer = window.setTimeout(quiet, 0);
    });
  };
  if (document.readyState === "complete") painted();
  else window.addEventListener("load", painted, { once: true });
  return () => {
    cancelled = true;
    window.removeEventListener("load", painted);
    cancelAnimationFrame(frame);
    window.clearTimeout(timer);
    if (idle) view.cancelIdleCallback?.(idle);
  };
}

// The next idle slice, for splitting optional work into short tasks.
export function nextIdle(timeout = 600) {
  const view = window as IdleWindow;
  return new Promise<void>((resolve) => {
    if (view.requestIdleCallback)
      view.requestIdleCallback(() => resolve(), { timeout });
    else window.setTimeout(resolve, 60);
  });
}

// Phones and other narrow, touch-first screens draw the koi at a lower density.
export function compactScreen() {
  return matchMedia("(pointer: coarse), (max-width: 42rem)").matches;
}
