# Instalação

Para o Koi 1.0 alpha. Instale a CLI koi com o instalador de shell e rode koi setup para adicionar a skill Junji ao seu agente de código e, se quiser, o yokai. Confira com koi doctor e atualize com koi update.

Estas instruções valem para o Koi 1.0 alpha. Versões anteriores eram instaladas a partir de um clone com `./install.sh`. Se você usava o antigo comando `koi` de preparação de projeto, veja [Migrar da CLI do Koi](/docs/koi/cli).

## O que você instala

Um instalador coloca o comando `koi` na sua máquina. Depois, `koi setup` instala o resto na mesma versão:

- A skill Junji vai para o seu agente de código. Ela basta para planejar e executar fases você mesmo com `/junji next`. Os comandos de quadro dela são `koi board status` e `koi board move`, então o Junji precisa do `koi` no seu `PATH`.
- A skill auxiliar do Yokai, opcional (sensores, avaliação de tiers, imagens de sandbox).
- O binário `yokai`, opcional, que executa fases preparadas sem supervisão. O `koi setup` pergunta antes de instalá-lo.

`koi doctor` confere tudo, e `koi update` leva tudo junto para uma versão mais nova.

<figure class="diagram" aria-labelledby="dg-install-caption">
<figcaption id="dg-install-caption">Um instalador, um setup</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-install-caption">
<svg viewBox="0 0 560 184" width="560" height="184" role="img" aria-labelledby="dg-install-title dg-install-desc">
<title id="dg-install-title">Instalando o koi</title>
<desc id="dg-install-desc">O instalador do koi coloca o binário koi no seu PATH. Depois, koi setup copia a skill Junji para o seu agente de código e, se você quiser, instala o binário yokai da mesma versão. koi doctor confere os dois.</desc>
<defs><marker id="dg-install-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="192" height="48" rx="4"/>
<text class="dg-label" x="96" y="48">koi-installer.sh</text>
<path class="dg-line" d="M196 48H220" marker-end="url(#dg-install-head)"/>
<rect class="dg-box" x="224" y="24" width="144" height="48" rx="4"/>
<text class="dg-label" x="296" y="48">Binário koi</text>
<path class="dg-line" d="M372 48H396" marker-end="url(#dg-install-head)"/>
<rect class="dg-box is-solid" x="400" y="24" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="480" y="48">koi setup</text>
<path class="dg-line" d="M416 76V96H296V116" marker-end="url(#dg-install-head)"/>
<rect class="dg-box" x="0" y="120" width="192" height="48" rx="4"/>
<text class="dg-label" x="96" y="144">Agente de código</text>
<path class="dg-line" d="M220 144H196" marker-end="url(#dg-install-head)"/>
<rect class="dg-box" x="224" y="120" width="144" height="48" rx="4"/>
<text class="dg-label" x="296" y="144">Skill Junji</text>
<rect class="dg-box" x="400" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="144">Binário yokai</text>
<path class="dg-line is-dashed" d="M480 76V116" marker-end="url(#dg-install-head)"/>
<text class="dg-note is-start" x="496" y="96">opcional</text>
</svg>
</div>
</figure>

## 1. Instale um agente de código

Instale um dos agentes que o Yokai aceita e entre na sua conta nele: Claude Code, Codex, Cursor CLI, OpenCode ou Google Antigravity. Se você só usa o Junji, qualquer agente que carregue skills funciona. O `koi setup` também conhece o Gemini CLI.

O Yokai inicia o binário ACP do agente a partir do seu `PATH` (`claude-agent-acp`, `codex-acp`, `cursor-agent`, `opencode`). Se ele não estiver lá, instale do registry ACP depois de instalar o koi, por exemplo `koi agents install claude`. Uma execução nunca baixa um agente sozinha. [Agentes](/docs/koi/agents) traz a lista, as regras de checksum e onde ficam as instalações. [Comandos do Yokai](/docs/yokai/cli#login-dos-agentes) mostra como cada agente faz login.

## 2. Instale o koi

No macOS ou no Linux, rode o instalador de shell desta versão:

<!-- x-release-please-start-version -->
```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.11/koi-installer.sh | sh
```
<!-- x-release-please-end -->

O instalador coloca o `koi` em `$CARGO_HOME/bin`, que é `~/.cargo/bin` se você não mudou nada, e termina pedindo que você rode `koi setup`. Confira se essa pasta está no seu `PATH`.

## 3. Rode o koi setup

```bash
koi setup
```

O setup encontra os agentes de código da sua máquina (Claude Code, Codex, Cursor, OpenCode, Gemini CLI) e pergunta em duas telas:

1. Quais agentes recebem a skill Junji. Os agentes encontrados já vêm marcados; mova com as setas e marque com espaço.
2. O que mais instalar, cada item um Sim ou Não que você troca com as setas esquerda e direita:
   - O `yokai` (padrão: sim). Ele roda o `yokai-installer.sh` da mesma release, então o `yokai` fica ao lado do `koi`, na mesma versão.
   - A skill auxiliar do Yokai, opcional.
   - De onde vêm as skills, quando o Node está instalado: do arquivo `koi-skills.tar.gz` da release deste koi (o padrão, para que as skills sempre combinem com o binário) ou de `npx skills add getkoi/koi`.

Enter na segunda tela instala. Esc antes disso sai sem mudar nada. Depois o setup mostra cada passo enquanto roda e termina com um resumo e o próximo comando.

<Clip name="koi-setup" />

A tela usa as cores do seu terminal. Defina `NO_COLOR=1` para tirar as cores e `KOI_REDUCED_MOTION=1` para tirar as animações.

Se o agente já estava aberto, reinicie-o ou recarregue as skills. Digite `/junji` no agente para confirmar que ele vê a skill.

Em scripts e CI, aceite os padrões sem perguntas: `koi setup --yes`. Escolha agentes com `--agent claude --agent codex`, pule partes com `--no-helper-skill` ou `--no-yokai` e aponte para um arquivo local com `--skills-archive <caminho>`. Sem terminal, o `koi setup` não tenta adivinhar e pede `--yes`. O setup só instala para os agentes que detectou ou que você indicou: se não achar nenhum (sem `~/.claude`, `~/.codex`, `~/.cursor`, `~/.config/opencode` ou `~/.gemini`, e sem programa de agente no `PATH`), o assistente ainda deixa você escolher, e o `koi setup --yes` para e pede `--agent`, por exemplo `koi setup --yes --agent claude`.

No Claude Code, você ainda pode instalar as skills como plugins. Junji, Yokai e este site ficam em um repositório só, o [getkoi/koi](https://github.com/getkoi/koi), que também é o marketplace de plugins:

```text
/plugin marketplace add getkoi/koi
/plugin install junji@getkoi
```

`npx skills add getkoi/koi --skill junji` (ou `--skill yokai`) também funciona com qualquer agente. O Junji continua precisando do `koi` para os comandos de quadro: quando o `koi` falta, a skill para e mostra o comando de instalação acima, e só edita o quadro à mão se você recusar.

## 4. Confira a instalação

```bash
koi doctor
```

Ele mostra as versões do `koi` e do `yokai` e se elas batem, as skills instaladas em cada agente e suas versões comparadas à do `koi`, e problemas de `PATH`, como uma cópia antiga escondendo a nova. Dentro de um projeto Junji, também mostra o progresso do quadro e roda o `yokai doctor`, que confere o Git, o agente e o adaptador, os arquivos da execução e a revisão do gate. Nada é alterado. Para conferir também o login:

```bash
yokai doctor --probe
```

Em um repositório sem execução do Junji, o `koi doctor` pula as checagens do projeto. Rode `/junji begin` no agente primeiro.

Para uma olhada rápida, rode `koi` sem comando. Ele lista o que está instalado, marca o que está atrasado e termina com o comando a rodar em seguida. Não muda nada e não acessa a rede; o `koi doctor` continua sendo a checagem completa.

<Clip name="koi-status" />

## Atualizações

```bash
koi update
```

O `koi update` instala a versão mais nova do `koi` e do `yokai`, a mesma para os dois, e copia de novo as skills que o `koi setup` instalou, para que combinem. No terminal, ele mostra as três etapas enquanto rodam, cada uma com o que encontrou (por exemplo `1.0.0-alpha.9 → 1.0.0-alpha.10`), e termina com um resumo; Esc durante a abertura sai sem mudar nada, e em um script ele imprime linhas simples. Ele não mexe nos agentes: o `koi agents update` atualiza os que o koi instalou, e o `koi doctor` avisa quando um deles tem versão nova. Enquanto o Koi estiver em alpha, beta ou release candidate, ele segue as pré-versões. O `koi` e o `yokai` avisam sobre uma versão nova no máximo uma vez por dia ("koi X available — run `koi update`"). Eles nunca se atualizam sozinhos e ficam em silêncio em CI, em execuções headless e no sandbox.

## Modo sandbox

O modo sandbox não pede nada a mais. Na primeira execução em sandbox, o Yokai baixa da release do GitHub o `yokai` para Linux da mesma versão, confere o sha256 e guarda uma cópia. `yokai doctor` mostra qual cópia será usada. Veja [Modo sandbox](/docs/architecture/sandbox#binários-linux).

## O que pode dar errado

- `koi: command not found` depois do instalador de shell. Adicione `~/.cargo/bin` ao `PATH` e abra um terminal novo.
- Uma etapa do `koi setup` falha. A tela marca a etapa, diz que as etapas seguintes não rodaram e mostra o motivo abaixo. Corrija a causa e rode `koi setup` de novo.

- O agente não reconhece `/junji`. A skill foi instalada para outro agente, ou o agente não foi reiniciado. O `koi doctor` mostra onde ficam as skills de cada agente.
- O `koi doctor` diz que a versão de uma skill é diferente da do `koi`. Rode `koi update`, ou `koi setup --sync` para copiar as skills de novo na versão atual.
- O `yokai doctor` diz que o agente não está instalado. Coloque o binário ACP do agente no seu `PATH` ou rode o comando que ele mostra, por exemplo `koi agents install claude`. Veja [Agentes](/docs/koi/agents).
- O doctor diz que o agente não está configurado. Faça login pelo próprio agente, por exemplo `claude auth login`, ou `/connect` no OpenCode. O Yokai não tem login próprio.

<Clip name="koi-setup-failure" />

Próximo passo: [Primeira execução](/docs/koi/quickstart).
