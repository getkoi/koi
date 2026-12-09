import {
  hammerTitle,
  paths,
  sensorsTitle,
  storyTitle,
  waysTitle,
  words,
  type Language,
} from "../lib/site";
import { Icon } from "./Icon";
import {
  placeholderStyle,
  sizes as imageSizes,
  storySrcSet,
} from "../lib/images";
const teasers = {
  article: {
    image: "/blog/harvest-engineering/01-fertile-soil.webp",
    title: { pt: storyTitle, en: storyTitle },
    eyebrow: { pt: "Caderno do autor", en: "Field notes" },
    summary: {
      pt: "Como divido a atenção entre preparar o terreno, deixar o agente trabalhar e conferir o que cresceu.",
      en: "How I split my attention between preparing the ground, letting the agent work, and checking what grew.",
    },
  },
  sensors: {
    // Borrowed from Harvest Engineering until this story has its own plate.
    image: "/blog/harvest-engineering/05-harvest.webp",
    title: sensorsTitle,
    eyebrow: { pt: "Nota técnica", en: "Technical note" },
    summary: {
      pt: "O que é um sensor, o que ele entrega e como o Yokai roda os seus, para o agente não relatar um sucesso que não teve.",
      en: "What a sensor is, what it gives you, and how Yokai runs yours, so the agent cannot report a pass it did not get.",
    },
  },
  hammer: {
    image: "/blog/not-a-hammer/00-toolbox.webp",
    title: hammerTitle,
    eyebrow: { pt: "Ensaio", en: "Essay" },
    summary: {
      pt: "O Koi é mais uma ferramenta na sua caixa. Um espadachim do século XVII explica por que isso é bom.",
      en: "Koi is one more tool in your box. A seventeenth-century swordsman explains why that is good.",
    },
  },
  ways: {
    image: "/blog/koi-paths/00-three-paths.webp",
    title: waysTitle,
    eyebrow: { pt: "Ensaio", en: "Essay" },
    summary: {
      pt: "O Koi devolve tempo. Três rumos para ele: viver mais, produzir mais ou criar o que nunca coube.",
      en: "Koi gives you time back. Three things to do with it: live more, do more, or build what never fit.",
    },
  },
};
export function StoryTeaser({
  lang,
  story = "article",
  sizes = imageSizes.story,
}: {
  lang: Language;
  story?: keyof typeof teasers;
  // The width the plate is shown at, where the page lays it out narrower
  // than a story index does.
  sizes?: string;
}) {
  const t = teasers[story],
    raster = t.image.endsWith(".webp");
  return (
    <a className="story-teaser" href={paths[lang][story]}>
      <img
        src={t.image}
        srcSet={raster ? storySrcSet(t.image) : undefined}
        sizes={raster ? sizes : undefined}
        style={placeholderStyle(t.image)}
        width="768"
        height="512"
        loading="lazy"
        decoding="async"
        alt=""
      />
      <div>
        <span className="eyebrow">{t.eyebrow[lang]}</span>
        <h2>{t.title[lang]}</h2>
        <p>{t.summary[lang]}</p>
        <span className="text-link">
          {words[lang].read} <Icon name="arrow" />
        </span>
      </div>
    </a>
  );
}
