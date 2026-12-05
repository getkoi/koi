import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { Link } from "@tanstack/react-router";
import { readingTasks, taskTopics } from "../lib/handbook";
import { PageLink } from "./PageLink";
import catalog from "../generated/catalog.json";
import { words, type Language } from "../lib/site";
import { Icon } from "./Icon";
import { ArticleContents, type Section } from "./ArticleContents";
import { docKinds, kindLabels } from "../lib/catalog";

const exactPage = { exact: true, includeSearch: false };
const groups = [
  { id: "koi", en: "Koi", pt: "Koi" },
  { id: "architecture", en: "Architecture", pt: "Arquitetura" },
  { id: "junji", en: "Junji", pt: "Junji" },
  { id: "yokai", en: "Yokai", pt: "Yokai" },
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
  const label = pt ? "Índice do manual" : "Handbook contents";
  return (
    <div className="wrap handbook" data-contents={!!sections?.length}>
      <nav className="handbook-rail" ref={rail} aria-label={label}>
        <h2 className="rail-heading">{label}</h2>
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
          <ul className="rail-shortcuts">
            <li>
              <PageLink lang={lang} page="docs" activeOptions={exactPage}>
                {pt ? "Visão geral" : "Overview"}
              </PageLink>
            </li>
            {readingTasks(lang).map((task) => (
              <li key={task.id}>
                {task.id === "guide" ? (
                  <PageLink lang={lang} page="guide" activeOptions={exactPage}>
                    {task.title}
                  </PageLink>
                ) : (
                  <Link
                    to="/$locale/docs/$"
                    params={{ locale: lang, _splat: task.id }}
                    activeOptions={exactPage}
                  >
                    {task.title}
                  </Link>
                )}
              </li>
            ))}
            <li>
              <PageLink lang={lang} page="recipes" activeOptions={exactPage}>
                {words[lang].recipes}
              </PageLink>
            </li>
          </ul>
          <h3 className="rail-reference">{pt ? "Por ferramenta" : "By tool"}</h3>
          {groups.map((entry) => {
            const group = entry.id,
              name = entry[lang];
            const topics = catalog[lang].filter(
              (topic) =>
                topic.group === group &&
                !taskTopics.some((id) => id === topic.id),
            );
            const open =
              page.split("/")[0] === group &&
              !taskTopics.some((id) => id === page);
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
                  // Diátaxis: the tool's own page first, then one list per kind.
                  const entryPage = topics.filter((t) => t.id === group);
                  const rest = topics.filter((t) => t.id !== group);
                  const kinds = docKinds.filter((k) =>
                    rest.some((t) => t.kind === k),
                  );
                  return (
                    <>
                      {entryPage.length > 0 && (
                        <ul className="rail-tree">{entryPage.map(item)}</ul>
                      )}
                      {kinds.map((k) => (
                        <div className="rail-kind" key={k}>
                          {kinds.length > 1 && (
                            <h4 className="rail-kind-label">
                              {kindLabels[k][lang]}
                            </h4>
                          )}
                          <ul className="rail-tree">
                            {rest.filter((t) => t.kind === k).map(item)}
                          </ul>
                        </div>
                      ))}
                    </>
                  );
                })()}
              </details>
            );
          })}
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
