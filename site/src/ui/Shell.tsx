import { Menu } from "@base-ui/react/menu";
import { useEffect, useRef, type ReactNode } from "react";
import {
  paths,
  words,
  repo,
  languages,
  translatePath,
  type Language,
} from "../lib/site";
import { PageLink } from "./PageLink";
import { Icon } from "./Icon";
import { useVerbHash } from "./useVerbHash";

export function Brand({ lang }: { lang: Language }) {
  return (
    <PageLink
      className="brand"
      lang={lang}
      page="home"
      aria-label={lang === "pt" ? "Koi, início" : "Koi, home"}
    >
      <span className="seal" aria-hidden="true">
        鯉
      </span>
      <span>koi</span>
    </PageLink>
  );
}
function Popup({
  label,
  trigger,
  children,
  style,
}: {
  label: string;
  trigger: ReactNode;
  children: ReactNode;
  style: string;
}) {
  return (
    <Menu.Root>
      <Menu.Trigger className={"nav-control " + style} aria-label={label}>
        {trigger}
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner sideOffset={8} align="end" className="popover-layer">
          <Menu.Popup className="popup">{children}</Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}
export function Header({ lang, path }: { lang: Language; path: string }) {
  const verbHash = useVerbHash();
  const bar = useRef<HTMLElement>(null);
  useEffect(() => {
    const header = bar.current;
    if (!header) return;
    const measure = () =>
      document.documentElement.style.setProperty(
        "--topbar-height",
        header.offsetHeight + "px",
      );
    // The observer reports the first size after layout, without forcing one
    // during hydration.
    const observer = new ResizeObserver(measure);
    observer.observe(header);
    return () => observer.disconnect();
  }, []);
  const t = words[lang],
    p = paths[lang];
  const active = (url: string) =>
    path === url || path.startsWith(url + "/") ? ("page" as const) : undefined;
  const items = ["docs", "stories", "author"] as const;
  return (
    <>
      <a className="skip" href="#main">
        {t.skip}
      </a>
      <header className="top" ref={bar}>
        <div className="wrap top-inner">
          <Brand lang={lang} />
          <nav
            className="desktop-nav"
            aria-label={
              lang === "pt" ? "Navegação principal" : "Primary navigation"
            }
          >
            {items.map((key) => (
              <PageLink
                key={key}
                lang={lang}
                page={key}
                aria-current={active(p[key])}
              >
                {t[key]}
              </PageLink>
            ))}
          </nav>
          <div className="nav-end">
            <Popup
              label={t.language}
              style="lang-control"
              trigger={
                <>
                  <Icon name="globe" size={16} />
                  {lang.toUpperCase()}
                  <Icon name="down" size={12} />
                </>
              }
            >
              {(["pt", "en"] as const).map((l) => (
                <Menu.LinkItem
                  key={l}
                  href={
                    translatePath(path, l) +
                    (path.endsWith("/docs/junji/guide") ? verbHash : "")
                  }
                  hrefLang={languages[l]}
                  lang={languages[l]}
                  closeOnClick
                >
                  {l === "pt" ? "Português (Brasil)" : "English (US)"}
                  {l === lang && <Icon name="check" size={16} />}
                </Menu.LinkItem>
              ))}
            </Popup>
            <a className="repo-link" href={repo}>
              GitHub <Icon name="external" size={14} />
            </a>
            <Popup
              label={t.menu}
              style="mobile-toggle"
              trigger={<Icon name="menu" />}
            >
              {(["guide", ...items] as const).map((key) => (
                <Menu.LinkItem key={key} href={p[key]} closeOnClick>
                  {t[key]}
                </Menu.LinkItem>
              ))}
              <Menu.LinkItem href={repo}>
                GitHub <Icon name="external" size={14} />
              </Menu.LinkItem>
            </Popup>
          </div>
        </div>
      </header>
    </>
  );
}
export function Footer({ lang, path }: { lang: Language; path: string }) {
  const t = words[lang],
    p = paths[lang];
  return (
    <footer className="foot">
      <div className="wrap foot-inner">
        <Brand lang={lang} />
        <a href={p.author}>Matheus P. Silva</a>
        <a href={p.stories}>{t.stories}</a>
        <a href="/llms.txt">llms.txt</a>
        <a
          href={translatePath(path, lang === "pt" ? "en" : "pt")}
          hrefLang={lang === "pt" ? "en-US" : "pt-BR"}
        >
          {lang === "pt" ? "English" : "Português"}
        </a>
      </div>
    </footer>
  );
}
