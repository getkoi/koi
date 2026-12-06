import { paths, prompt, type Language } from "../lib/site";
import { CopyBox } from "../ui/CopyBox";
import { Icon } from "../ui/Icon";
import { Handbook } from "../ui/Handbook";
import { Clip } from "../ui/Clip";
// The koi installer for the current release; release PRs bump the version on the marked line.
const install =
  "curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.11/koi-installer.sh | sh"; // x-release-please-version
export function Guide({ lang }: { lang: Language }) {
  const pt = lang === "pt",
    p = paths[lang];
  const sections = [
    { id: "install", text: pt ? "Instalar" : "Install" },
    {
      id: "prompt",
      text: pt ? "Primeiro chat" : "First chat",
    },
    {
      id: "review",
      text: pt ? "Conferir o resultado" : "Check the result",
    },
    {
      id: "finish",
      text: pt ? "Deixar rodar" : "Let it run",
    },
  ];
  return (
    <Handbook lang={lang} page="guide" sections={sections}>
      <div className="reader">
        <header className="reading-head">
          <a className="eyebrow" href={p.docs}>
            {pt
              ? "Documentação / Primeiros passos"
              : "Documentation / Getting started"}
          </a>
          <h1>{pt ? "Começar com o Koi" : "Get started with Koi"}</h1>
          <p>
            {pt
              ? "Escolha um problema do seu projeto. No chat, você planeja a mudança com o agente e acompanha a primeira fase. Depois, deixa o resto rodar sozinho e só entra quando o Koi chamar. Comece com um projeto Git, o seu agente e os testes do projeto."
              : "Pick a problem in your project. In the chat, you plan the change with the agent and watch the first phase. Then you let the rest run on its own and step in only when Koi calls you. Start with a Git project, your coding agent, and its test suite."}
          </p>
        </header>
        <div className="prose">
          <h2 id="install">{sections[0].text}</h2>
          <p>
            {pt
              ? "Abra o terminal e instale o koi. O koi setup instala o Junji: selecione o agente que você usa e depois abra-o na pasta do projeto."
              : "Run this in a terminal to install koi. koi setup installs Junji: select the agent you use, then open it at the root of your project."}
          </p>
          <CopyBox
            lang={lang}
            label="Terminal"
            text={`${install}\nkoi setup`}
          />
          <Clip name="getting-started" lang={lang} />
          <p>
            {pt
              ? "Sem o koi, use npx skills add getkoi/koi --skill junji (o Junji vai pedir o koi para os comandos de quadro). No Claude Code, você também pode instalar como plugin: "
              : "Without koi, use npx skills add getkoi/koi --skill junji (Junji will ask for koi for its board commands). In Claude Code you can install it as a plugin instead: "}
            <code>/plugin marketplace add getkoi/koi</code>
            {pt ? ", depois " : ", then "}
            <code>/plugin install junji@getkoi</code>.
          </p>
          <h2 id="prompt">{sections[1].text}</h2>
          <p>
            {pt
              ? "Abra o agente na mesma pasta. Copie a mensagem abaixo e substitua os trechos entre colchetes pelo problema e pelo resultado que você espera."
              : "Open your agent in the same directory. Copy the message below and replace the bracketed text with your problem and the outcome you want."}
          </p>
          <CopyBox
            lang={lang}
            label={pt ? "Prompt inicial" : "Starter prompt"}
            text={prompt[lang]}
          />
          <h2 id="review">{sections[2].text}</h2>
          <p>
            {pt
              ? "Depois de aprovar a fase, confira o diff, a saída dos testes e o commit. Abra o quadro em "
              : "After approving the phase, check the diff, test output, and commit. Open the board in "}
            <code>.koi/run/BOARD.json</code>
            {pt ? " e procure " : " and look for "}
            <code>nextAction</code>.
          </p>
          <h2 id="finish">{sections[3].text}</h2>
          <p>
            {pt
              ? "Se a primeira fase ficou como você esperava, deixe as outras rodarem sozinhas. No mesmo chat, envie:"
              : "If the first phase looks right, let the remaining phases run on their own. In the same chat, send:"}
          </p>
          <CopyBox lang={lang} label={pt ? "No chat" : "In chat"} text="/junji goal" />
          <p>
            {pt
              ? "O agente executa cada fase em um subagente novo e confere as verificações antes de seguir. Ele para quando uma verificação falha, quando chega a uma fase marcada para aprovação ou quando não sobra nenhuma fase, e mostra o motivo. Aí é a sua vez: teste a entrega, acrescente trabalho com /junji iterate ou encerre com /junji consolidate."
              : "The agent runs each phase in a fresh subagent and checks it before moving on. It stops when a check fails, at a phase you marked as gated, or when no phase is left, and shows you why. Then it’s your turn: try the change, add work with /junji iterate, or close the run with /junji consolidate."}
          </p>
          <p>
            {pt
              ? "O goal precisa de um agente com objetivos longos e subagentes. Para rodar em um terminal, em um servidor ou no CI, com juiz, recuperação e teto de custo, use o Yokai."
              : "goal needs an agent with long-running goals and subagents. To run in a terminal, on a server, or in CI, with a judge, recovery, and a cost ceiling, use Yokai."}
          </p>
          <a className="text-link" href={p.docs + "/koi/autonomous"}>
            {pt ? "Rodar sozinho" : "Run on its own"} <Icon name="arrow" />
          </a>
        </div>
      </div>
    </Handbook>
  );
}
