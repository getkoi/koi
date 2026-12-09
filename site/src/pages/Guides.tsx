import catalog from "../generated/catalog.json";
import { paths, words, type Language } from "../lib/site";
import { isGuide, topicPath } from "../lib/i18n";
import { Handbook } from "../ui/Handbook";
export function Guides({ lang }: { lang: Language }) {
  const pt = lang === "pt",
    p = paths[lang];
  const guides = catalog[lang].filter((topic) => isGuide(topic.id));
  return (
    <Handbook lang={lang} page="guides">
      <article className="reader">
        <header className="reading-head">
          <h1>{words[lang].guides}</h1>
          <p>
            {pt
              ? "Cada guia leva você do começo ao fim de uma tarefa real. Siga na ordem, ou escolha o que combina com o seu momento."
              : "Each guide takes you through a real task from start to finish. Follow them in order, or pick the one that fits where you are."}
          </p>
        </header>
        <div className="prose">
          {guides.map((guide) => (
            <section key={guide.id}>
              <h2>
                <a href={topicPath(lang, guide.id)}>{guide.title}</a>
              </h2>
              <p>{guide.description}</p>
            </section>
          ))}
          <p>
            {pt
              ? "Para consultar um comando ou um arquivo, vá para a "
              : "To look up a command or a file, go to the "}
            <a href={p.docs}>{pt ? "documentação" : "documentation"}</a>.
          </p>
        </div>
      </article>
    </Handbook>
  );
}
