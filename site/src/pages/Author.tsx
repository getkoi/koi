import {
  paths,
  github,
  linkedin,
  author,
  repo,
  storyTitle,
  waysTitle,
  type Language,
} from "../lib/site";
import { Icon } from "../ui/Icon";
import { placeholderStyle } from "../lib/images";

export function Author({ lang }: { lang: Language }) {
  const pt = lang === "pt";
  return (
    <div className="reader author-page">
      <header className="reading-head">
        <span className="eyebrow">
          {pt ? "Sobre o autor" : "About the author"}
        </span>
        <div className="author-id">
          <img
            src="/authors/matheusps.webp"
            style={placeholderStyle("/authors/matheusps.webp")}
            alt={author}
            width="112"
            height="112"
          />
          <div>
            <h1>{author}</h1>
            <p className="author-links">
              <a
                href={github}
                target="_blank"
                rel="noopener noreferrer"
                aria-label={
                  pt
                    ? `@matheusps, ${author} no GitHub (abre em nova aba)`
                    : `@matheusps, ${author} on GitHub (opens in a new tab)`
                }
              >
                @matheusps <Icon name="external" size={14} />
              </a>
              <a
                href={linkedin}
                target="_blank"
                rel="noopener noreferrer"
                aria-label={
                  pt
                    ? `LinkedIn de ${author} (abre em nova aba)`
                    : `${author} on LinkedIn (opens in a new tab)`
                }
              >
                LinkedIn <Icon name="external" size={14} />
              </a>
            </p>
          </div>
        </div>
      </header>
      <div className="prose">
        <h2>{pt ? "Sobre mim" : "About me"}</h2>
        <p>
          {pt
            ? "Sou engenheiro e desenvolvo apps há mais de 15 anos. Faço meu melhor trabalho em ferramentas para desenvolvedores, e a minha especialidade é DX. Construo o que eu mesmo gostaria de usar, com a experiência humana em primeiro lugar. Levo curadoria a sério: invisto as horas que forem necessárias para cada detalhe ficar ótimo."
            : "I’m an engineer with more than 15 years of building apps. Developer tools are where I do my best work, and DX is my specialty. I build the tools I’d want to use myself, with the human experience first. I hold everything I ship to a high bar, and I’ll spend the hours it takes to get the details right."}
        </p>
        <h2>{pt ? "Por que criei o Koi" : "Why I built Koi"}</h2>
        <p>
          {pt
            ? "Quando comecei a programar com agentes, percebi que ainda passava boa parte do dia vigiando tarefas que já tinha delegado. Às vezes, esperava uma etapa terminar só para dizer ao agente que podia seguir."
            : "Ever caught yourself watching a chat just so you could tell the agent to keep going? I did that all the time. Coding had changed, yet I was still checking in on work I’d already handed off."}
        </p>
        <p>
          {pt
            ? "Criei o Koi para recuperar esse tempo. Combino com o agente o que queremos alcançar e como vamos verificar o resultado. Depois, as fases seguem sozinhas, e eu só entro quando o trabalho precisa do meu julgamento."
            : "I built Koi to get that time back. The agent and I agree on what we want and how we’ll check it. Then the phases run on their own, and I step in only when the work needs my judgment."}
        </p>
        <p>
          {pt
            ? "O plano e os resultados ficam no repositório, então qualquer sessão ou agente pega a próxima fase. Posso trocar de ferramenta no meio do projeto e escolher o modelo certo para cada fase."
            : "The plan and the results live in the repo, so any session or agent can pick up the next phase. I can switch tools midway and choose the right model for each phase."}
        </p>
        <p>
          <a href={paths[lang].article}>
            {pt
              ? `Conto como trabalho assim no artigo ${storyTitle}.`
              : `I wrote about this way of working in ${storyTitle}.`}
          </a>
        </p>
        <h2>
          {pt ? "O que o Koi pode fazer por você" : "What Koi can do for you"}
        </h2>
        <p>
          {pt
            ? "O tempo que o Koi devolve pode virar descanso, alcance ou projetos novos. Mapeei esses rumos em um texto mais filosófico: "
            : "The time Koi gives back can become rest, reach or new projects. I mapped those directions in a more philosophical piece: "}
          <a href={paths[lang].ways}>{waysTitle[lang]}</a>.
        </p>
        <a className="text-link" href={repo}>
          {pt ? "Ver o projeto no GitHub" : "Find the project on GitHub"}{" "}
          <Icon name="external" />
        </a>
      </div>
    </div>
  );
}
