import { paths, prompt, type Language } from "../lib/site";
import { CopyBox } from "../ui/CopyBox";
import { Icon } from "../ui/Icon";
import { Handbook } from "../ui/Handbook";
// The koi installer for the current release; release PRs bump the version on the marked line.
const install =
  "curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.1/koi-installer.sh | sh"; // x-release-please-version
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
      text: pt ? "Segundo chat" : "Second chat",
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
              ? "Escolha um problema do seu projeto. No primeiro chat, você vai planejar a mudança e executar uma fase. No segundo, o agente vai consultar o repositório para descobrir de onde continuar."
              : "Koi saves your progress in the repository. Pick a problem in your project. Plan the change and run a phase in one chat, then open another to pick up where you left off. Start with a Git project, your coding agent, and its test suite."}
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
              ? "Abra um chat novo no mesmo repositório. Você pode até trocar de agente. Cole a mensagem e veja se ele encontra o resultado da última fase e o próximo passo."
              : "Open a fresh chat in the same repository. You can even switch agents. Paste the message and check whether it finds the last phase’s outcome and the next step."}
          </p>
          <CopyBox
            lang={lang}
            label={pt ? "Prompt de retomada" : "Resume prompt"}
            text={
              pt
                ? "Leia .koi/run/BOARD.json e .koi/run/NOTES.md. O que foi verificado na última fase e qual é o próximo passo? Aguarde minha confirmação."
                : "Read .koi/run/BOARD.json and .koi/run/NOTES.md. What was verified in the last phase, and what comes next? Wait for my confirmation."
            }
          />
          <p>
            {pt
              ? "Se o resultado estiver de acordo com o que você esperava e houver outra fase no quadro, envie este comando no novo chat."
              : "If the outcome looks right and the board lists another phase, send this in the new chat."}
          </p>
          <CopyBox lang={lang} label={pt ? "No chat" : "In chat"} text="/junji next" />
          <a className="text-link" href={p.docs + "/koi/resume"}>
            {pt ? "Retomar o trabalho" : "Resume work"} <Icon name="arrow" />
          </a>
        </div>
      </div>
    </Handbook>
  );
}
