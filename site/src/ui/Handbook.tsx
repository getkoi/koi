import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { Link } from "@tanstack/react-router";
import { PageLink } from "./PageLink";
import catalog from "../generated/catalog.json";
import { words, type Language } from "../lib/site";
import { Icon } from "./Icon";
import { ArticleContents, type Section } from "./ArticleContents";
import { docKinds } from "../lib/catalog";
import { lastTopic, overviewTopic, startTopics } from "../lib/handbook";
import { isGuide } from "../lib/i18n";

const exactPage = { exact: true, includeSearch: false };
// Everything here is Koi, so the pages about Koi as a whole sit at the top of
// the rail, outside any group. Only the tools and the architecture are groups.
const groups = [
  { id: "junji", en: "Junji", pt: "Junji" },
  { id: "yokai", en: "Yokai", pt: "Yokai" },
  { id: "architecture", en: "Architecture", pt: "Arquitetura" },
] as const;

export function Handbook({
  lang,
  page,
  children,
  sections,
}: {
  lang: Language;
  page: string;
  children: ReactNode;
  sections?: Section[];
}) {
  const pt = lang === "pt";

  const id = useId();
  const [expanded, setExpanded] = useState(false);
  const rail = useRef<HTMLElement>(null);

  useEffect(() => {
    setExpanded(false);
    const nav = rail.current;
    const link = nav?.querySelector<HTMLElement>('a[aria-current="page"]');
    const group = link?.closest("details");
    if (group) group.open = true;
    if (!nav || !link || nav.scrollHeight <= nav.clientHeight) return;
    const delta =
      link.getBoundingClientRect().top - nav.getBoundingClientRect().top;
    if (delta < 0 || delta > nav.clientHeight - link.offsetHeight) {
      nav.scrollTop += delta - nav.clientHeight / 2;
    }
  }, [lang, page]);
  // The tutorials have their own tab and their own short rail.
  const guides = page === "guides" || isGuide(page);
  const label = guides ? words[lang].guides : words[lang].docs;
  const topicLink = ({ id, title }: { id: string; title: string }) => (
    <li key={id}>
      <Link
        to="/$locale/docs/$"
        params={{ locale: lang, _splat: id }}
        activeOptions={exactPage}
      >
        {title}
      </Link>
    </li>
  );
  const general = catalog[lang].filter(
    (topic) =>
      topic.group === "koi" &&
      topic.id !== overviewTopic,
  );
  const tutorials = catalog[lang].filter((topic) => isGuide(topic.id));
  const start = startTopics.flatMap(
    (id) => general.find((topic) => topic.id === id) ?? [],
  );
  const more = general.filter((topic) => !start.includes(topic));
  return (
    <div className="wrap handbook" data-contents={!!sections?.length}>
      <nav className="handbook-rail" ref={rail} aria-label={label}>
        <button
          className="rail-toggle"
          type="button"
          aria-expanded={expanded}
          aria-controls={id}
          onClick={() => setExpanded(!expanded)}
        >
          <Icon name="book" size={17} /> {label} <Icon name="down" size={15} />
        </button>
        <div className="rail-content" id={id} data-expanded={expanded}>
          {guides && (
            <ul className="rail-shortcuts">
              <li>
                <PageLink lang={lang} page="guides" activeOptions={exactPage}>
                  {pt ? "Todos os guias" : "All guides"}
                </PageLink>
              </li>
              {tutorials.map(({ id, title }) => (
                <li key={id}>
                  <Link
                    to="/$locale/guides/$"
                    params={{ locale: lang, _splat: id.slice("guides/".length) }}
                    activeOptions={exactPage}
                  >
                    {title}
                  </Link>
                </li>
              ))}
            </ul>
          )}
          {!guides && <>
          <ul className="rail-shortcuts">
            <li>
              <PageLink lang={lang} page="docs" activeOptions={exactPage}>
                {pt ? "Visão geral" : "Overview"}
              </PageLink>
            </li>
            {start.map(topicLink)}
            {docKinds
              .flatMap((k) => more.filter((t) => t.kind === k))
              .sort((a, b) => +(a.id === lastTopic) - +(b.id === lastTopic))
              .map(topicLink)}
          </ul>
          {groups.map((entry) => {
            const group = entry.id,
              name = entry[lang];
            const topics = catalog[lang].filter(
              (topic) => topic.group === group,
            );
            // The recipe pages live under Yokai: one after Sensors, one after
            // Sandboxes.
            const open =
              page.split("/")[0] === group ||
              ((page === "recipes" || page === "sandboxRecipes") &&
                group === "yokai");
            return (
              <details className="rail-group" name={id} key={group} open={open}>
                <summary>
                  {name}
                  <Icon name="down" size={14} />
                </summary>
                {(() => {
                  const item = ({ id, title }: { id: string; title: string }) => (
                    <li key={id}>
                      <Link
                        to="/$locale/docs/$"
                        params={{ locale: lang, _splat: id }}
                        activeOptions={exactPage}
                      >
                        {title}
                      </Link>
                    </li>
                  );
                  // The tool's own page first. Junji lists its pages by kind;
                  // Yokai and Architecture are read in order.
                  const rest = topics.filter((t) => t.id !== group);
                  const pages = [
                    ...topics.filter((t) => t.id === group),
                    ...(group === "junji"
                      ? docKinds.flatMap((k) => rest.filter((t) => t.kind === k))
                      : rest),
                  ];
                  return (
                    <ul className="rail-tree">
                      {pages.flatMap((topic) => {
                        const recipes =
                          topic.id === "yokai/sensors"
                            ? "recipes"
                            : topic.id === "yokai/sandbox"
                              ? "sandboxRecipes"
                              : null;
                        return recipes
                          ? [
                              item(topic),
                              <li key={recipes} className="rail-sub">
                                <PageLink
                                  lang={lang}
                                  page={recipes}
                                  activeOptions={exactPage}
                                >
                                  {pt ? "Receitas" : "Recipes"}
                                </PageLink>
                              </li>,
                            ]
                          : [item(topic)];
                      })}
                    </ul>
                  );
                })()}
              </details>
            );
          })}
          </>}
        </div>
        <noscript>
          <style>
            {
              ".handbook-rail .rail-content{display:block}.handbook-rail .rail-toggle{display:none}@media(max-width:55rem){.handbook-rail{position:static}.rail-content{max-height:none}}"
            }
          </style>
        </noscript>
      </nav>
      {sections?.length ? (
        <ArticleContents
          key={`contents-${lang}-${page}`}
          sections={sections}
          lang={lang}
        />
      ) : null}
      <div className="handbook-page" key={lang + page}>
        {children}
      </div>
    </div>
  );
}
