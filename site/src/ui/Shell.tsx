import { SiteSearch } from "./SiteSearch";
import {
  Suspense,
  lazy,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import type { NavItem } from "./NavMenu";
import {
  paths,
  words,
  repo,
  sponsors,
  languages,
  translatePath,
  type Language,
  authorSite,
} from "../lib/site";
import { PageLink } from "./PageLink";
import { Icon } from "./Icon";
import { useVerbHash } from "./useVerbHash";

export function Brand({ lang }: { lang: Language }) {
  return (
    // The name is the visible word plus a hidden hint, not an aria-label, so a
    // voice command that says what it sees ("click koi") reaches the link.
    <PageLink className="brand" lang={lang} page="home">
      <span className="seal" aria-hidden="true">
        鯉
      </span>
      <span>koi</span>
      <span className="sr-only">{lang === "pt" ? ", início" : ", home"}</span>
    </PageLink>
  );
}
const NavMenu = lazy(() => import("./NavMenu"));
const NavDrawer = lazy(() => import("./NavDrawer"));
// Until a reader reaches for it, the menu is a plain button with the same
// look. Hover, focus or touch loads the real menu; a click opens it.
function Popup({
  label,
  trigger,
  items,
  style,
  drawer = false,
}: {
  label: string;
  trigger: ReactNode;
  items: NavItem[];
  style: string;
  // The phone's menu rises from the bottom edge instead of dropping down.
  drawer?: boolean;
}) {
  const [menu, setMenu] = useState<null | { open: number; focus: boolean }>(
    null,
  );
  const standIn = (
    <button
      type="button"
      className={"nav-control " + style}
      aria-label={label}
      aria-haspopup={drawer ? "dialog" : "menu"}
      aria-expanded={false}
      onPointerEnter={(event) =>
        event.pointerType === "mouse" &&
        setMenu((m) => m ?? { open: 0, focus: false })
      }
      // Only keyboard focus swaps the button early: a tap focuses it too, and
      // replacing it then would swallow the click that follows.
      onFocus={(event) =>
        event.currentTarget.matches(":focus-visible") &&
        setMenu((m) => m ?? { open: 0, focus: true })
      }
      onClick={() => setMenu((m) => ({ open: (m?.open ?? 0) + 1, focus: true }))}
    >
      {trigger}
    </button>
  );
  if (!menu) return standIn;
  const Loaded = drawer ? NavDrawer : NavMenu;
  return (
    <Suspense fallback={standIn}>
      <Loaded
        label={label}
        trigger={trigger}
        style={style}
        items={items}
        open={menu.open}
        focus={menu.focus}
      />
    </Suspense>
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
  const items = ["docs", "guides", "stories", "pricing"] as const;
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
                // The router marks Documentation as current on a tutorial,
                // because the address starts with /docs.
              >
                {t[key]}
              </PageLink>
            ))}
            <a href={authorSite} target="_blank" rel="noopener noreferrer">
              {t.author} <Icon name="external" size={14} />
            </a>
          </nav>
          <div className="nav-end">
            <SiteSearch lang={lang} />
            <Popup
              label={`${lang.toUpperCase()}, ${t.language}`}
              style="lang-control"
              trigger={
                <>
                  <Icon name="globe" size={16} />
                  {lang.toUpperCase()}
                  <Icon name="down" size={12} />
                </>
              }
              items={(["pt", "en"] as const).map((l) => ({
                key: l,
                href:
                  translatePath(path, l) +
                  (path.endsWith("/docs/junji") ? verbHash : ""),
                hrefLang: languages[l],
                lang: languages[l],
                content: (
                  <>
                    {l === "pt" ? "Português (Brasil)" : "English (US)"}
                    {l === lang && <Icon name="check" size={16} />}
                  </>
                ),
              }))}
            />
            <a className="repo-link" href={repo}>
              GitHub <Icon name="external" size={14} />
            </a>
            <Popup
              label={t.menu}
              style="mobile-toggle"
              drawer
              trigger={<Icon name="menu" />}
              items={[
                ...items.map((key) => ({
                  key,
                  href: p[key],
                  content: t[key],
                })),
                {
                  key: "author",
                  href: authorSite,
                  external: true,
                  newTab: true,
                  content: (
                    <>
                      {t.author} <Icon name="external" size={14} />
                    </>
                  ),
                },
                {
                  key: "repo",
                  href: repo,
                  external: true,
                  content: (
                    <>
                      GitHub <Icon name="external" size={14} />
                    </>
                  ),
                },
              ]}
            />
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
        <a href={authorSite} target="_blank" rel="noopener noreferrer">
          Matheus P. Silva
        </a>
        <a href={p.stories}>{t.stories}</a>
        <a href={sponsors}>{lang === "pt" ? "Patrocinar" : "Sponsor"}</a>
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
