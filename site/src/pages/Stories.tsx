import { useRef } from "react";
import { storyTitle } from "../lib/site";
import { paths, words, author, type Language } from "../lib/site";
import { StoryTeaser } from "../ui/StoryTeaser";
import { useReveal } from "../ui/reveal";
import { storyHtml } from "../generated/stories.json";
export function Stories({ lang }: { lang: Language }) {
  const list = useRef<HTMLDivElement>(null);
  useReveal(list);
  return (
    <div className="wrap stories" ref={list}>
      <header className="reading-head">
        <h1>{words[lang].stories}</h1>
        <p>
          {lang === "pt"
            ? "Notas de quem usa e constrói o Koi."
            : "Field notes from building and using Koi."}
        </p>
      </header>
      <StoryTeaser lang={lang} />
    </div>
  );
}
export function Article({ lang }: { lang: Language }) {
  const pt = lang === "pt",
    p = paths[lang];
  return (
    <article className="reader">
      <header className="reading-head">
        <a className="eyebrow" href={p.stories}>
          {words[lang].stories}
        </a>
        <h1>{storyTitle}</h1>
        <div className="byline">
          <img src="/authors/matheusps.webp" width="32" height="32" alt="" />
          <a href={p.author}>{author}</a>
          <time dateTime="2026-09-02">
            {pt ? "2 set. 2026" : "Sep 2, 2026"}
          </time>
        </div>
      </header>
      <div
        className="prose story-body"
        dangerouslySetInnerHTML={{ __html: storyHtml[lang] }}
      />
    </article>
  );
}
