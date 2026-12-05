import { useState } from "react";
import { paths, type Language } from "../lib/site";
import { starterVerbs, verbs, type Verb } from "../lib/verbs";
import { Icon } from "./Icon";
import { cardArt, cardSrc, cardSrcSet, placeholderStyle, sizes } from "../lib/images";

export function VerbIndex({
  lang,
  preview = false,
}: {
  lang: Language;
  preview?: boolean;
}) {
  const pt = lang === "pt";
  const guide = paths[lang].docs + "/junji#verb-index-title";
  const entries = preview ? starterVerbs : (Object.keys(verbs) as Verb[]);
  return (
    <section className="verb-index" aria-labelledby="verb-index-title">
      <header>
        <h2 id="verb-index-title">
          {preview
            ? pt
              ? "Da ideia à primeira fase"
              : "From an idea to the first phase"
            : pt
              ? "Escolha um verbo"
              : "Choose a verb"}
        </h2>
        {preview && (
          <a className="text-link" href={guide}>
            {pt ? "Ver os 12 verbos" : "See all 12 verbs"}{" "}
            <Icon name="arrow" size={16} />
          </a>
        )}
      </header>
      <ul className="verb-plates">
        {entries.map((verb) => (
          <li key={verb} id={preview ? undefined : "verb-" + verb}>
            <VerbCard
              verb={verb}
              lang={lang}
              href={paths[lang].docs + "/junji/" + verb}
            />
          </li>
        ))}
      </ul>
    </section>
  );
}

const summaries: Record<Verb, [string, string]> = {
  begin: ["Prepara o repositório para começar.", "Get the repository ready."],
  research: [
    "Busca uma resposta e guarda as fontes.",
    "Find an answer and save the sources.",
  ],
  design: [
    "Define como a interface deve funcionar.",
    "Work out how the interface should behave.",
  ],
  plan: [
    "Descreve a mudança e como testá-la.",
    "Describe the change and how to test it.",
  ],
  grill: [
    "Esclarece uma dúvida no plano.",
    "Clear up an ambiguous requirement.",
  ],
  refine: ["Divide o plano em fases.", "Split the plan into phases."],
  next: ["Implementa e testa uma fase.", "Build and test one phase."],
  brief: ["Mostra o que já dá para experimentar.", "See what’s ready to try."],
  goal: ["Executa várias fases em sequência.", "Run several phases in order."],
  review: [
    "Revisa as mudanças da branch.",
    "Review the changes on the branch.",
  ],
  iterate: [
    "Acrescenta fases ao trabalho concluído.",
    "Add follow-up phases to the run.",
  ],
  consolidate: [
    "Documenta a entrega e encerra o trabalho.",
    "Document the result and close the run.",
  ],
};
function VerbCard({
  verb,
  lang,
  href,
}: {
  verb: Verb;
  lang: Language;
  href: string;
}) {
  const [flipped, setFlipped] = useState(false);
  const pt = lang === "pt";
  const summary = summaries[verb][pt ? 0 : 1];
  return (
    <>
      <div className="verb-card" data-flipped={flipped}>
        <button
          type="button"
          className="card-toggle"
          aria-pressed={flipped}
          aria-label={(pt ? "Virar carta " : "Flip card ") + verb}
          aria-describedby={flipped ? "card-summary-" + verb : undefined}
          onClick={() => setFlipped((value) => !value)}
        />
        <span className="card-turn">
          <span className="card-face card-front" aria-hidden="true">
            <img
              className="card-print"
              src={cardSrc(verb)}
              srcSet={cardSrcSet(verb)}
              sizes={sizes.plate}
              style={placeholderStyle(cardArt(verb))}
              alt=""
              width="640"
              height="896"
              loading="lazy"
              decoding="async"
            />
          </span>
          <span className="card-face card-back" aria-hidden={!flipped}>
            <strong>{verb}</strong>
            <span id={"card-summary-" + verb}>{summary}</span>
            <a
              href={href}
              tabIndex={flipped ? 0 : -1}
              aria-label={(pt ? "Ler sobre " : "Read about ") + verb}
            >
              {pt ? "Ler o guia" : "Read guide"} ↗
            </a>
          </span>
        </span>
      </div>
      <a className="card-guide" href={href}>
        {verb} <span aria-hidden="true">↗</span>
      </a>
    </>
  );
}
