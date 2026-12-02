import { useSyncExternalStore } from "react";

function subscribe(listener: () => void) {
  window.addEventListener("hashchange", listener);
  return () => window.removeEventListener("hashchange", listener);
}

function current() {
  return /^#verb-[a-z]+$/.test(window.location.hash)
    ? window.location.hash
    : "";
}

export function useVerbHash() {
  return useSyncExternalStore(subscribe, current, () => "");
}
