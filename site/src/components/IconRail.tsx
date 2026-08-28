import { Tooltip } from "@base-ui/react/tooltip";
import { Github } from "pixelarticons/react/Github.js";
import { useEffect, useState, type ReactNode } from "react";
import {
  BookMark,
  ChevronLeftIcon,
  ChevronRightIcon,
  RobotMark,
} from "../icons/docs/pixels";
import { surfaceFromPath, type Surface } from "../lib/surface";

const STORAGE_KEY = "koi-rail-collapsed";
const GH = "https://github.com/getkoi/koi";
const HOURS = ["yoru", "yoi", "asa", "hiru"] as const;
type Hour = (typeof HOURS)[number];

function isHour(value: string | null | undefined): value is Hour {
  return HOURS.includes(value as Hour);
}

function readHour(): Hour {
  if (typeof document === "undefined") return "yoru";
  const theme = document.documentElement.dataset.theme;
  return isHour(theme) ? theme : "yoru";
}

function RailTip({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Tooltip.Root>
      {children}
      <Tooltip.Portal>
        <Tooltip.Positioner side="right" sideOffset={8} className="z-[80] max-docs:hidden">
          <Tooltip.Popup className="rounded-[2px] border border-line bg-obsidian px-2 py-1 font-mono text-[0.72rem] text-bone shadow-accent">
            {label}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

type RailItem = {
  id: Surface | "llms";
  href: string;
  name: string;
  ariaLabel: string;
  kind: "img" | "book" | "robot";
  src?: string;
};

const ITEMS: RailItem[] = [
  { id: "koi", href: "/", name: "koi", ariaLabel: "koi — home", kind: "img", src: "/yoru-koi.svg" },
  {
    id: "junji",
    href: "/junji",
    name: "junji",
    ariaLabel: "junji — the method",
    kind: "img",
    src: "/yoru-sentinel.svg",
  },
  { id: "yokai", href: "/yokai", name: "yokai", ariaLabel: "yokai", kind: "img", src: "/yoru-kitsune.svg" },
  { id: "docs", href: "/docs", name: "docs", ariaLabel: "documentation", kind: "book" },
  {
    id: "recipes",
    href: "/recipes",
    name: "recipes",
    ariaLabel: "recipes",
    kind: "img",
    src: "/niguiri.svg",
  },
  { id: "llms", href: "/llms.txt", name: "llms.txt", ariaLabel: "llms.txt", kind: "robot" },
];

function itemCurrent(item: RailItem, surface: Surface, pathname: string) {
  if (item.id === "llms") {
    return pathname === "/llms.txt" || pathname.endsWith("/llms.txt");
  }
  if (pathname === "/llms.txt" || pathname.endsWith("/llms.txt")) return false;
  return surface === item.id;
}

function RailIcon({ item }: { item: RailItem }) {
  if (item.kind === "book") {
    return <BookMark className="icon-rail__img h-7 w-7 shrink-0" />;
  }
  if (item.kind === "robot") {
    return <RobotMark className="icon-rail__img h-7 w-7 shrink-0" />;
  }
  return (
    <img
      className="icon-rail__img"
      src={item.src}
      alt=""
      width={28}
      height={28}
      decoding="async"
    />
  );
}

function ThemeToggle({ id, collapsed }: { id: string; collapsed: boolean }) {
  const [hour, setHour] = useState<Hour>("yoru");

  useEffect(() => {
    setHour(readHour());
    function onChange(event: Event) {
      const theme = (event as CustomEvent<{ theme?: string }>).detail?.theme;
      setHour(isHour(theme) ? theme : readHour());
    }
    document.addEventListener("koi:theme-change", onChange);
    return () => document.removeEventListener("koi:theme-change", onChange);
  }, []);

  const inner = (
    <>
      <span className="theme-toggle__glyph" aria-hidden="true">
        <span className="theme-toggle__dot" data-h="yoru" />
        <span className="theme-toggle__dot" data-h="yoi" />
        <span className="theme-toggle__dot" data-h="asa" />
        <span className="theme-toggle__dot" data-h="hiru" />
      </span>
      {collapsed ? null : <span className="icon-rail__name">{hour}</span>}
    </>
  );

  if (!collapsed) {
    return (
      <button
        type="button"
        className="theme-toggle"
        id={id}
        aria-label="Cycle theme hour"
        title="Cycle theme (yoru → yoi → asa → hiru)"
        suppressHydrationWarning
      >
        {inner}
      </button>
    );
  }

  return (
    <RailTip label={hour}>
      <Tooltip.Trigger
        delay={200}
        className="theme-toggle"
        id={id}
        aria-label="Cycle theme hour"
        title="Cycle theme (yoru → yoi → asa → hiru)"
        suppressHydrationWarning
      >
        {inner}
      </Tooltip.Trigger>
    </RailTip>
  );
}

function GitHubLink({ collapsed }: { collapsed: boolean }) {
  const inner = (
    <>
      <Github
        width={24}
        height={24}
        fill="currentColor"
        aria-hidden="true"
        className="icon-rail__pixelicon"
        style={{ imageRendering: "pixelated" }}
      />
      {collapsed ? null : <span className="icon-rail__name">GitHub</span>}
    </>
  );

  if (!collapsed) {
    return (
      <a className="icon-rail__gh" href={GH} target="_blank" rel="noopener">
        {inner}
      </a>
    );
  }

  return (
    <RailTip label="GitHub">
      <Tooltip.Trigger
        delay={200}
        closeOnClick
        render={
          <a
            className="icon-rail__gh"
            href={GH}
            target="_blank"
            rel="noopener"
            aria-label="koi on GitHub"
          />
        }
      >
        {inner}
      </Tooltip.Trigger>
    </RailTip>
  );
}

function RailLink({
  item,
  current,
  collapsed,
}: {
  item: RailItem;
  current: boolean;
  collapsed: boolean;
}) {
  const inner = (
    <>
      <RailIcon item={item} />
      {collapsed ? null : <span className="icon-rail__name">{item.name}</span>}
    </>
  );

  const linkProps = {
    className: "icon-rail__link",
    href: item.href,
    "aria-current": current ? ("page" as const) : undefined,
    "data-surface": item.id === "llms" ? undefined : item.id,
    "aria-label": collapsed ? item.ariaLabel : undefined,
  };

  if (!collapsed) {
    return <a {...linkProps}>{inner}</a>;
  }

  return (
    <Tooltip.Root>
      <Tooltip.Trigger delay={200} closeOnClick render={<a {...linkProps} />}>
        {inner}
      </Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Positioner side="right" sideOffset={8} className="z-[80] max-docs:hidden">
          <Tooltip.Popup className="rounded-[2px] border border-line bg-obsidian px-2 py-1 font-mono text-[0.72rem] text-bone shadow-accent">
            {item.name}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

function ExpandToggle({
  collapsed,
  onToggle,
}: {
  collapsed: boolean;
  onToggle: () => void;
}) {
  const label = collapsed ? "Expand sidebar" : "Collapse sidebar";

  if (!collapsed) {
    return (
      <button
        type="button"
        className="icon-rail__expand"
        aria-label={label}
        aria-expanded={true}
        onClick={onToggle}
      >
        <ChevronLeftIcon />
        <span className="icon-rail__name">Collapse</span>
      </button>
    );
  }

  return (
    <Tooltip.Root>
      <Tooltip.Trigger
        delay={200}
        aria-label={label}
        aria-expanded={false}
        onClick={onToggle}
        className="icon-rail__expand"
      >
        <ChevronRightIcon />
      </Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Positioner side="right" sideOffset={8} className="z-[80] max-docs:hidden">
          <Tooltip.Popup className="rounded-[2px] border border-line bg-obsidian px-2 py-1 font-mono text-[0.72rem] text-bone shadow-accent">
            {label}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

export default function IconRail({
  pathname,
}: {
  surface: Surface;
  pathname: string;
}) {
  const [collapsed, setCollapsed] = useState(true);
  const [ready, setReady] = useState(false);
  const [path, setPath] = useState(pathname);

  useEffect(() => {
    function syncPath() {
      setPath(location.pathname);
    }
    document.addEventListener("astro:page-load", syncPath);
    return () => document.removeEventListener("astro:page-load", syncPath);
  }, []);

  useEffect(() => {
    try {
      setCollapsed(localStorage.getItem(STORAGE_KEY) !== "0");
    } catch {
      /* storage is optional */
    }
    setReady(true);
  }, []);

  useEffect(() => {
    if (!ready) return;
    const value = collapsed ? "true" : "false";
    document.documentElement.dataset.railCollapsed = value;
    const shell = document.querySelector<HTMLElement>(".site-shell");
    if (shell) shell.dataset.railCollapsed = value;
  }, [collapsed, ready]);

  useEffect(() => {
    document.dispatchEvent(new CustomEvent("koi:rail-ready"));
  }, [collapsed]);

  function toggle() {
    const shell = document.querySelector<HTMLElement>(".site-shell");
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const desktop = window.matchMedia("(min-width: 961px)").matches;
    if (shell && !reduce && desktop) {
      shell.dataset.railMotion = "true";
      document.documentElement.dataset.railMotion = "true";
      window.setTimeout(() => {
        delete shell.dataset.railMotion;
        delete document.documentElement.dataset.railMotion;
      }, 200);
    }
    setCollapsed((currentCollapsed) => {
      const next = !currentCollapsed;
      try {
        localStorage.setItem(STORAGE_KEY, next ? "1" : "0");
      } catch {
        /* storage is optional */
      }
      return next;
    });
  }

  const links: ReactNode = ITEMS.map((item) => (
    <RailLink
      key={item.id}
      item={item}
      current={itemCurrent(item, surfaceFromPath(path), path)}
      collapsed={collapsed}
    />
  ));

  return (
    <Tooltip.Provider>
      <aside className="icon-rail" id="icon-rail" data-expanded={collapsed ? "false" : "true"}>
        <div className="icon-rail__main">
          <ExpandToggle collapsed={collapsed} onToggle={toggle} />
          <nav className="icon-rail__nav" aria-label="Primary">
            {links}
          </nav>
        </div>
        <div className="icon-rail__tools">
          <details className="icon-rail__more">
            <summary className="icon-rail__more-btn" aria-label="Theme and GitHub">
              <span className="icon-rail__more-dots" aria-hidden="true" />
            </summary>
            <div className="icon-rail__more-panel">
              <ThemeToggle id="theme-toggle" collapsed />
              <GitHubLink collapsed />
            </div>
          </details>
          <div className="icon-rail__desktop-tools">
            <ThemeToggle id="theme-toggle-desktop" collapsed={collapsed} />
            <GitHubLink collapsed={collapsed} />
          </div>
        </div>
      </aside>
    </Tooltip.Provider>
  );
}
