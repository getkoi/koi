import {
  hammerTitle,
  published,
  sensorsTitle,
  storyTitle,
  waysTitle,
} from "../lib/site";
import { paths, words, author, authorSite, type Language } from "../lib/site";
import { StoryTeaser } from "../ui/StoryTeaser";
import {
  hammerHtml,
  sensorsHtml,
  storyHtml,
  waysHtml,
} from "../generated/stories.json";
export type Story = "article" | "ways" | "sensors" | "hammer";
const stories = {
  article: {
    title: { pt: storyTitle, en: storyTitle },
    html: storyHtml,
    date: published.article,
    shown: { pt: "2 set. 2026", en: "Sep 2, 2026" },
  },
  ways: {
    title: waysTitle,
    html: waysHtml,
    date: published.ways,
    shown: { pt: "3 dez. 2026", en: "Dec 3, 2026" },
  },
  hammer: {
    title: hammerTitle,
    html: hammerHtml,
    date: published.hammer,
    shown: { pt: "9 dez. 2026", en: "Dec 9, 2026" },
  },
  sensors: {
    title: sensorsTitle,
    html: sensorsHtml,
    date: published.sensors,
    shown: { pt: "7 dez. 2026", en: "Dec 7, 2026" },
  },
};
export function Stories({ lang }: { lang: Language }) {
  return (
    <div className="wrap stories">
      <header className="reading-head">
        <h1>{words[lang].stories}</h1>
        <p>
          {lang === "pt"
            ? "Notas de quem usa e constrói o Koi."
            : "Field notes from building and using Koi."}
        </p>
      </header>
      <StoryTeaser lang={lang} story="hammer" />
      <StoryTeaser lang={lang} story="sensors" />
      <StoryTeaser lang={lang} story="ways" />
      <StoryTeaser lang={lang} />
    </div>
  );
}
export function Article({
  lang,
  story = "article",
}: {
  lang: Language;
  story?: Story;
}) {
  const p = paths[lang],
    s = stories[story];
  return (
    <article className="reader">
      <header className="reading-head">
        <a className="eyebrow" href={p.stories}>
          {words[lang].stories}
        </a>
        <h1>{s.title[lang]}</h1>
        <div className="byline">
          <img src="/authors/matheusps.webp" width="32" height="32" alt="" />
          <a href={authorSite} target="_blank" rel="noopener noreferrer">
            {author}
          </a>
          <time dateTime={s.date}>{s.shown[lang]}</time>
        </div>
      </header>
      <div
        className="prose story-body"
        dangerouslySetInnerHTML={{ __html: s.html[lang] }}
      />
    </article>
  );
}
