import {
  paths,
  github,
  linkedin,
  sponsors,
  author,
  repo,
  storyTitle,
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
            ? "Sou engenheiro e crio apps há mais de 15 anos. Onde rendo mais é em ferramentas para desenvolvedores, e DX (developer experience) é a minha especialidade. Faço ferramentas que eu mesmo amo usar, sempre com a experiência humana em primeiro lugar. Cuido de cada detalhe e invisto as horas que forem precisas para essa experiência ficar ótima."
            : "I’m an engineer who has been building apps for over 15 years. I do my best work on developer tools, and developer experience (DX) is my specialty. I build tools I love to use myself, always putting the human experience first. I curate every detail and put in the hours it takes to make that experience great."}
        </p>
        <h2>{pt ? "Por que criei o Koi" : "Why I built Koi"}</h2>
        <p>
          {pt
            ? "Quando comecei a programar com agentes, percebi que ainda passava boa parte do dia acompanhando tarefas que já tinha delegado. Às vezes, eu esperava o fim de uma etapa apenas para dizer ao agente que podia seguir."
            : "Ever caught yourself watching a chat just so you could tell the agent to keep going? I did that all the time. Coding had changed, yet I was still checking in on work I’d already handed off."}
        </p>
        <p>
          {pt
            ? "Criei o Koi para recuperar esse tempo. Com ele, participo quando o trabalho precisa do meu julgamento. No início, defino com o agente o que queremos alcançar e como vamos verificar o resultado. Depois, as fases seguem sozinhas: ele implementa a mudança e roda os testes enquanto eu cuido de outra coisa. Ele só me chama quando é preciso escolher um caminho, rever o plano ou avaliar a entrega."
            : "I built Koi to get that time back. I step in when the work needs my judgment. At the start, the agent and I agree on what we want to achieve and how we’ll check the result. Then the phases keep running on their own: it writes the code and runs the tests while I work on something else. It only calls me in when there’s a choice to make, a plan to rethink, or a result to review."}
        </p>
        <p>
          {pt
            ? "Em projetos que duram semanas, a diferença aparece mais. Deixo o trabalho rodando e entro só quando sou chamado. Cada fase parte do plano e dos resultados guardados no repositório, então não importa qual sessão ou qual agente pega a próxima. Essa flexibilidade também vale para as ferramentas. Posso continuar usando o agente com que já trabalho, trocar de ferramenta no meio do projeto e escolher um modelo mais econômico para uma fase simples ou um mais capaz para um problema difícil. O Koi tornou meu dia mais produtivo, e foi por isso que quis compartilhá-lo com outros desenvolvedores."
            : "I feel the difference most on projects that last weeks. I leave the work running and step in when I’m asked. Every phase starts from the plan and test results in the repo, so it doesn’t matter which session or agent picks up the next one. That flexibility extends to my tools, too. I can use the coding agent I already know, switch tools midway through a project, and pick a cheaper model for routine work or a more capable one for a harder problem. That’s made my days better. I shared Koi because I figured other developers might like that time back too."}
        </p>
        <p>
          <a href={paths[lang].article}>
            {pt
              ? `Conto mais sobre essa experiência no artigo ${storyTitle}.`
              : `I wrote about this way of working in ${storyTitle}.`}
          </a>
        </p>
        <aside className="sponsor" id="sponsor">
          <Icon name="heart" size={32} />
          <div>
            <h2>{pt ? "Considere virar um sponsor" : "Consider sponsoring Koi"}</h2>
            <p>
              {pt
                ? "O Koi é gratuito e de código aberto. Se ele já poupou algumas horas do seu dia, considere me patrocinar no GitHub. O GitHub não cobra taxa de patrocínios feitos por contas pessoais, então o valor chega inteiro para mim."
                : "Koi is free and open source. If it has saved you some time, consider sponsoring me on GitHub. GitHub takes no fee on sponsorships from personal accounts, so all of it reaches me."}
            </p>
            <a className="action primary" href={sponsors}>
              {pt ? "Patrocinar no GitHub" : "Sponsor on GitHub"}{" "}
              <Icon name="external" size={15} />
            </a>
          </div>
        </aside>
        <a className="text-link" href={repo}>
          {pt ? "Ver o projeto no GitHub" : "Find the project on GitHub"}{" "}
          <Icon name="external" />
        </a>
      </div>
    </div>
  );
}
