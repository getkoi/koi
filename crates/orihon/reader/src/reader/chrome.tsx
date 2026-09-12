import { Menu } from "@base-ui/react/menu";
import { useEffect, useState, type ReactNode } from "react";

import { isEditableTarget } from "../review/selection";

export type Hour = "yoru" | "yoi" | "asa" | "hiru";

const HOURS: Array<{ id: Hour; label: string }> = [
  { id: "yoru", label: "yoru · night" },
  { id: "yoi", label: "yoi · evening" },
  { id: "asa", label: "asa · morning" },
  { id: "hiru", label: "hiru · day" },
];

export const readStoredHour = (): Hour => {
  const stored = localStorage.getItem("orihon-hour");
  if (stored === "yoru" || stored === "yoi" || stored === "asa" || stored === "hiru") {
    return stored;
  }
  return window.matchMedia?.("(prefers-color-scheme: light)").matches ? "hiru" : "yoru";
};

export function applyHour(hour: Hour) {
  window.document.documentElement.dataset.theme = hour;
  localStorage.setItem("orihon-hour", hour);
}

export function applyZen(zen: boolean) {
  window.document.documentElement.toggleAttribute("data-zen", zen);
  sessionStorage.setItem("orihon-zen", zen ? "1" : "0");
}

export const readStoredZen = (): boolean => sessionStorage.getItem("orihon-zen") === "1";

const zenShortcut = (): string =>
  typeof navigator !== "undefined" && /Mac|iPhone|iPad/u.test(navigator.platform)
    ? "⌘Z"
    : "Ctrl+Z";

export function ViewMenu({
  zen,
  onChange,
}: {
  zen: boolean;
  onChange: (zen: boolean) => void;
}) {
  return (
    <div className="hour-picker">
      <Menu.Root>
        <Menu.Trigger
          data-slot="icon-button"
          data-variant="ghost"
          data-size="sm"
          aria-label="View"
        >
          見
        </Menu.Trigger>
        <Menu.Portal>
          <Menu.Positioner sideOffset={6} align="end">
            <Menu.Popup className="hour-menu">
              <Menu.CheckboxItem
                className="hour-item view-item"
                checked={zen}
                closeOnClick
                onCheckedChange={onChange}
              >
                Zen mode
                <kbd data-slot="kbd">{zenShortcut()}</kbd>
              </Menu.CheckboxItem>
            </Menu.Popup>
          </Menu.Positioner>
        </Menu.Portal>
      </Menu.Root>
    </div>
  );
}

export function HourMenu({ hour, onChange }: { hour: Hour; onChange: (hour: Hour) => void }) {
  return (
    <div className="hour-picker">
      <Menu.Root>
        <Menu.Trigger
          data-slot="icon-button"
          data-variant="ghost"
          data-size="sm"
          aria-label="Hour"
        >
          時
        </Menu.Trigger>
        <Menu.Portal>
          <Menu.Positioner sideOffset={6} align="end">
            <Menu.Popup className="hour-menu">
              {HOURS.map((entry) => (
                <Menu.Item
                  key={entry.id}
                  className="hour-item"
                  onClick={() => onChange(entry.id)}
                  data-selected={hour === entry.id ? "" : undefined}
                >
                  {entry.label}
                </Menu.Item>
              ))}
            </Menu.Popup>
          </Menu.Positioner>
        </Menu.Portal>
      </Menu.Root>
    </div>
  );
}

export function ReaderChrome({
  identity,
  hour,
  onHour,
  zen,
  onZen,
  extra,
}: {
  identity?: ReactNode;
  hour: Hour;
  onHour: (hour: Hour) => void;
  zen?: boolean;
  onZen?: (zen: boolean) => void;
  extra?: ReactNode;
}) {
  return (
    <header className="reader-chrome">
      <a className="orihon-mark" href="#artifact-content" aria-label="Orihon artifact reader">
        <span aria-hidden="true">折</span>
        <span>orihon</span>
      </a>
      <div className="reader-identity">{identity}</div>
      <div className="chrome-tools">
        {extra}
        {onZen ? <ViewMenu zen={Boolean(zen)} onChange={onZen} /> : null}
        <HourMenu hour={hour} onChange={onHour} />
      </div>
    </header>
  );
}

export function useHour() {
  const [hour, setHour] = useState<Hour>(readStoredHour);
  useEffect(() => {
    applyHour(hour);
  }, [hour]);
  return [hour, setHour] as const;
}

export function useZen() {
  const [zen, setZen] = useState<boolean>(readStoredZen);
  useEffect(() => {
    applyZen(zen);
  }, [zen]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey) return;
      if (event.key !== "z" && event.key !== "Z") return;
      if (isEditableTarget(event.target)) return;
      event.preventDefault();
      setZen((current) => !current);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  return [zen, setZen] as const;
}
