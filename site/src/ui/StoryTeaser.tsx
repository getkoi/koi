import { paths, storyTitle, words, type Language } from "../lib/site";
import { Icon } from "./Icon";
export function StoryTeaser({ lang }: { lang: Language }) {
  const pt = lang === "pt";
  return (
    <a
      className="story-teaser"
      href={paths[lang].article}
      data-reveal=""
    >
      <img
        src="/blog/harvest-engineering/01-fertile-soil.webp"
        width="768"
        height="512"
        loading="lazy"
        alt=""
      />
      <div>
        <span className="eyebrow">
          {pt ? "Caderno do autor" : "Field notes"}
        </span>
        <h2>{storyTitle}</h2>
        <p>
          {pt
            ? "Como divido a atenção entre preparar o terreno, deixar o agente trabalhar e conferir o que cresceu."
            : "How I split my attention between preparing the ground, letting the agent work, and checking what grew."}
        </p>
        <span className="text-link">
          {words[lang].read} <Icon name="arrow" />
        </span>
      </div>
    </a>
  );
}
