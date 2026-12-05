import { useEffect, useRef, useState } from "react";
import { paths, words, type Language } from "../lib/site";
import {
  kindLabels,
  type Catalog,
  type Topic,
  type DocumentBody,
} from "../lib/catalog";
import catalogJson from "../generated/catalog.json";
import { Icon } from "../ui/Icon";
import { StressControl, stressTopics } from "../ui/StressControl";
import { readingTasks, taskTopics } from "../lib/handbook";
import { Handbook } from "../ui/Handbook";
import { VerbMap } from "../ui/VerbMap";
import { verbs, type Verb } from "../lib/verbs";
import { VerbIndex } from "../ui/VerbIndex";
import { useClips } from "../ui/Clip";
import {
  cardArt,
  cardSrc,
  cardSrcSet,
  placeholderStyle,
  portraitOf,
  sizes,
} from "../lib/images";
const catalog = catalogJson as Catalog;
export function Docs({ lang }: { lang: Language }) {
  const pt = lang === "pt",
    p = paths[lang];
  const [query, setQuery] = useState(""),
    [limit, setLimit] = useState(18),
    [fixture, setFixture] = useState("Demo");
  useEffect(() => {
    if (import.meta.env.DEV)
      setFixture(new URLSearchParams(location.search).get("data") || "Demo");
  }, []);
  const items: Topic[] = import.meta.env.DEV
    ? stressTopics(catalog[lang], fixture)
    : catalog[lang];
  const clean = (s: string) =>
    s
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLowerCase();
  const result = items
    .filter((it) => query.trim() || !taskTopics.some((id) => id === it.id))
    .filter((it) =>
      clean(
        [it.title, it.group, kindLabels[it.kind][lang], it.description].join(" "),
      ).includes(
        clean(query.trim()),
      ),
    );
  return (
    <Handbook
      lang={lang}
      page="docs"
      sections={[
        { id: "first-phase", text: pt ? "Guias" : "Guides" },
        {
          id: "browse",
          text: pt ? "Todos os tópicos" : "All topics",
        },
      ]}
    >
      <div className="library">
        <header className="reading-head">
          <h1>{words[lang].docs}</h1>
          <p>
            {pt
              ? "Koi reúne ferramentas para trabalhar com agentes de código. Elas compartilham o contexto no disco. Comece por Como o Koi funciona ou escolha um guia abaixo."
              : "Koi brings together tools for coding agents. They share context through files in your repository. Start with How Koi works or choose a guide below."}
          </p>
        </header>
        <section className="handbook-tasks">
          <h2 id="first-phase">{pt ? "Guias" : "Guides"}</h2>
          <div className="doc-list">
            {[
              {
                id: "koi",
                href: p.docs + "/koi",
                title: pt ? "Como o Koi funciona" : "How Koi works",
                detail: pt
                  ? "Veja como as fases rodam sozinhas e onde entram Junji e Yokai."
                  : "See how the phases run on their own and where Junji and Yokai fit.",
              },
              ...readingTasks(lang),
            ].map((task) => (
              <a key={task.id} href={task.href}>
                <div>
                  <h3>{task.title}</h3>
                  <p>{task.detail}</p>
                </div>
                <Icon name="arrow" size={16} />
              </a>
            ))}
          </div>
        </section>
        <div className="catalog-bar" id="verb-index-title">
          <h2 id="browse">{pt ? "Todos os tópicos" : "All topics"}</h2>
          <label className="search">
            <Icon name="search" />
            <input
              type="search"
              aria-label={pt ? "Buscar no manual" : "Search the handbook"}
              placeholder={pt ? "Buscar por assunto…" : "Search topics…"}
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setLimit(18);
              }}
            />
          </label>
        </div>
        <div className="doc-list">
          {result.slice(0, limit).map((it) => (
            <a key={it.id} href={p.docs + "/" + it.id}>
              <span className="topic-group">
                {it.group === "architecture" && pt ? "arquitetura" : it.group}
                {" · "}
                {kindLabels[it.kind][lang].toLowerCase()}
              </span>
              <div>
                <h3>{it.title}</h3>
                <p>{it.description}</p>
              </div>
              <Icon name="arrow" size={16} />
            </a>
          ))}
        </div>
        {!result.length && (
          <p role="status">
            {pt
              ? "Nenhum tópico encontrado. Tente “fase” ou “Yokai”."
              : "No matching topics. Try “phase” or “Yokai”."}
          </p>
        )}
        {result.length > limit && (
          <button
            className="action outline"
            onClick={() => setLimit((n) => n + 18)}
          >
            {pt ? "Mostrar mais tópicos" : "Show more topics"}
          </button>
        )}
        <aside className="ref-links">
          <a href={p.recipes}>
            {words[lang].recipes} <Icon name="arrow" size={15} />
          </a>
          <a href={lang === "pt" ? "/llms-pt.txt" : "/llms.txt"}>
            {pt ? "Documentação para agentes" : "Documentation for agents"}{" "}
            <Icon name="arrow" size={15} />
          </a>
        </aside>
        {import.meta.env.DEV && (
          <StressControl value={fixture} onChange={setFixture} />
        )}
      </div>
    </Handbook>
  );
}
export function Doc({
  lang,
  topic,
  body,
}: {
  lang: Language;
  topic: Topic;
  body: DocumentBody;
}) {
  const p = paths[lang],
    pt = lang === "pt",
    verbGuide = topic.id === "junji";
  const prose = useRef<HTMLDivElement>(null);
  useClips(prose, body.html);
  const [tool, verb] = topic.id.split("/");
  const card = portraitOf(topic.id);
  return (
    <Handbook
      lang={lang}
      page={topic.id}
      sections={
        verbGuide
          ? [
              {
                id: "verb-index-title",
                text: pt ? "Escolha um verbo" : "Choose a verb",
              },
              ...body.headings,
            ]
          : body.headings
      }
    >
      <article className={card ? "reader portrait-reader" : "reader"}>
        <header className="reading-head">
          {card && (
            <img
              className="doc-portrait"
              src={cardSrc(card)}
              srcSet={cardSrcSet(card)}
              sizes={sizes.portrait}
              fetchPriority="high"
              decoding="async"
              style={placeholderStyle(cardArt(card))}
              width="640"
              height="896"
              alt=""
            />
          )}
          <a className="eyebrow" href={p.docs}>
            {words[lang].docs} / {topic.group}
          </a>
          <h1>{topic.title}</h1>
          {(!pt || verbGuide || card || tool === "junji" || topic.id === "koi") && (
            <p>{topic.description}</p>
          )}
          {card && verb && <VerbMap current={verb as Verb} lang={lang} />}
        </header>
        <div
          className="prose"
          ref={prose}
          dangerouslySetInnerHTML={{ __html: body.html }}
        />
        {verbGuide && <VerbIndex lang={lang} />}
        <aside className="ref-links">
          <a href={p.docs}>{words[lang].docs}</a>
          <a href={"/read/" + lang + "/" + topic.id + ".md"}>Markdown</a>
        </aside>
      </article>
    </Handbook>
  );
}
