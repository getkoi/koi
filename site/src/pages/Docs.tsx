import { useRef } from "react";
import { paths, words, type Language } from "../lib/site";
import { type Topic, type DocumentBody } from "../lib/catalog";
import { Icon } from "../ui/Icon";
import { Handbook } from "../ui/Handbook";
import { VerbMap } from "../ui/VerbMap";
import { verbs, type Verb } from "../lib/verbs";
import { isGuide } from "../lib/i18n";
import { VerbIndex } from "../ui/VerbIndex";
import { useClips } from "../ui/Clip";
import { useCopyBoxes } from "../ui/copy-boxes";
import {
  cardArt,
  cardSrc,
  cardSrcSet,
  placeholderStyle,
  portraitOf,
  sizes,
} from "../lib/images";
export function Docs({
  lang,
  body,
}: {
  lang: Language;
  body: DocumentBody;
}) {
  const pt = lang === "pt",
    p = paths[lang];
  const prose = useRef<HTMLDivElement>(null);
  useClips(prose, body.html);
  useCopyBoxes(prose, body.html);
  return (
    <Handbook
      lang={lang}
      page="docs"
      sections={body.headings}
    >
      <div className="library">
        <article className="reader">
          <header className="reading-head">
            <h1>{pt ? "Como o Koi funciona" : "How Koi works"}</h1>
          </header>
          <div
            className="prose"
            ref={prose}
            dangerouslySetInnerHTML={{ __html: body.html }}
          />
        </article>
        <aside className="ref-links">
          <a href={p.guides}>
            {words[lang].guides} <Icon name="arrow" size={15} />
          </a>
          <a href={p.recipes}>
            {words[lang].recipes} <Icon name="arrow" size={15} />
          </a>
          <a href={lang === "pt" ? "/llms-pt.txt" : "/llms.txt"}>
            {pt ? "Documentação para agentes" : "Documentation for agents"}{" "}
            <Icon name="arrow" size={15} />
          </a>
        </aside>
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
    verbGuide = topic.id === "junji",
    guide = isGuide(topic.id);
  const prose = useRef<HTMLDivElement>(null);
  useClips(prose, body.html);
  useCopyBoxes(prose, body.html);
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
          {guide ? (
            <a className="eyebrow" href={p.guides}>
              {words[lang].guides}
            </a>
          ) : (
            <a className="eyebrow" href={p.docs}>
              {words[lang].docs}
              {topic.group === "koi" ? "" : " / " + topic.group}
            </a>
          )}
          <h1>{topic.title}</h1>
          {(!pt || verbGuide || card || tool === "junji") && (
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
          {guide ? (
            <a href={p.guides}>{words[lang].guides}</a>
          ) : (
            <a href={p.docs}>{words[lang].docs}</a>
          )}
          <a href={"/read/" + lang + "/" + topic.id + ".md"}>Markdown</a>
        </aside>
      </article>
    </Handbook>
  );
}
