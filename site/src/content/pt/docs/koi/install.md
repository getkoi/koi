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

Instale um agente de código e entre na sua conta nele. Para usar só o Junji, serve qualquer agente que carregue skills. O Yokai aceita Claude Code, Codex, Cursor CLI, OpenCode e Google Antigravity.

O Yokai também precisa do programa ACP do agente, que você instala depois do koi. [Configurar o agente](/docs/koi/agents) mostra a instalação e o login de cada um.

## 2. Instale o koi

No macOS ou no Linux, rode o instalador de shell desta versão:

<!-- x-release-please-start-version -->
```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.12/koi-installer.sh | sh
```
<!-- x-release-please-end -->

O instalador coloca o `koi` em `$CARGO_HOME/bin`, que é `~/.cargo/bin` se você não mudou nada, e termina pedindo que você rode `koi setup`. Confira se essa pasta está no seu `PATH`.

## 3. Rode o koi setup

```bash
koi setup
```

O setup encontra os agentes de código da sua máquina (Claude Code, Codex, Cursor, OpenCode, Gemini CLI) e pergunta em duas telas:

1. Quais agentes recebem a skill Junji. Os agentes encontrados já vêm marcados. Mova com as setas e marque com espaço.
2. O que mais instalar, cada item um Sim ou Não que você troca com as setas esquerda e direita:
   - O `yokai` (padrão: sim). Ele roda o `yokai-installer.sh` da mesma release, então o `yokai` fica ao lado do `koi`, na mesma versão.
   - A skill auxiliar do Yokai, opcional.
   - De onde vêm as skills, quando o Node está instalado. O padrão é o arquivo `koi-skills.tar.gz` da release deste koi, para que as skills sempre combinem com o binário. A outra opção é `npx skills add getkoi/koi`.

Enter na segunda tela instala. Esc antes disso sai sem mudar nada. Depois o setup mostra cada passo enquanto roda e termina com um resumo e o próximo comando.

<Clip name="koi-setup" />

Se o agente já estava aberto, reinicie-o ou recarregue as skills. Digite `/junji` no agente para confirmar que ele vê a skill.

A tela usa as cores do seu terminal. Defina `NO_COLOR=1` para tirar as cores e `KOI_REDUCED_MOTION=1` para tirar as animações.

### Em scripts e CI

O `koi setup --yes` aceita os padrões sem perguntar. Sem terminal, o `koi setup` não tenta adivinhar e pede `--yes`.

| Opção | O que faz |
| --- | --- |
| `--agent claude --agent codex` | Escolhe os agentes que recebem as skills |
| `--no-helper-skill` | Pula a skill auxiliar do Yokai |
| `--no-yokai` | Pula o binário `yokai` |
| `--skills-archive <caminho>` | Usa um arquivo de skills local |

O setup só instala para os agentes que detectou ou que você indicou. Ele detecta um agente pela pasta dele (`~/.claude`, `~/.codex`, `~/.cursor`, `~/.config/opencode` ou `~/.gemini`) ou pelo programa no `PATH`.

Se não acha nenhum, o assistente ainda deixa você escolher. Já o `koi setup --yes` para e pede `--agent`, por exemplo `koi setup --yes --agent claude`.

### Sem o koi setup

`npx skills add getkoi/koi --skill junji` (ou `--skill yokai`) instala uma skill em qualquer agente. No Claude Code, as skills também são plugins. O marketplace é o repositório [getkoi/koi](https://github.com/getkoi/koi), o mesmo do Junji, do Yokai e deste site:

```text
/plugin marketplace add getkoi/koi
/plugin install junji@getkoi
```

Nos dois casos, o Junji continua precisando do `koi` para os comandos de quadro. Quando o `koi` falta, a skill para e mostra o comando de instalação. Ela só edita o quadro à mão se você recusar.

## 4. Confira a instalação

```bash
koi doctor
```

O `koi doctor` não altera nada. Ele mostra:

- As versões do `koi` e do `yokai`, e se elas batem.
- As skills instaladas em cada agente, com a versão comparada à do `koi`.
- Problemas de `PATH`, como uma cópia antiga escondendo a nova.

Dentro de um projeto Junji, ele também mostra o progresso do quadro e roda o `yokai doctor`. Esse confere o Git, o agente e o adaptador, os arquivos da execução e a revisão do gate.

Em um repositório sem execução do Junji, as checagens do projeto são puladas. Rode `/junji begin` no agente primeiro.

Para conferir também o login do agente:

```bash
yokai doctor --probe
```

Para uma olhada rápida, rode `koi` sem comando. Ele lista o que está instalado, marca o que está atrasado e termina com o comando a rodar em seguida. Ele não muda nada e não acessa a rede, então o `koi doctor` continua sendo a checagem completa.

<Clip name="koi-status" />

## Atualizações

```bash
koi update
```

O `koi update` instala a versão mais nova do `koi` e do `yokai`, a mesma para os dois. Depois copia de novo as skills que o `koi setup` instalou, para que combinem.

- No terminal, ele mostra as três etapas enquanto rodam, cada uma com o que encontrou (por exemplo `1.0.0-alpha.9 → 1.0.0-alpha.10`), e termina com um resumo. Esc durante a abertura sai sem mudar nada.
- Em um script, ele imprime linhas simples.
- Ele não mexe nos agentes. O `koi agents update` atualiza os que o koi instalou, e o `koi doctor` avisa quando um deles tem versão nova.
- Enquanto o Koi estiver em alpha, beta ou release candidate, ele segue as pré-versões.

O `koi` e o `yokai` avisam sobre uma versão nova no máximo uma vez por dia ("koi X available — run `koi update`"). Eles nunca se atualizam sozinhos e ficam em silêncio em CI, em execuções headless e no sandbox.

## Modo sandbox

O modo sandbox não pede nada a mais. Na primeira execução em sandbox, o Yokai baixa da release do GitHub o `yokai` para Linux da mesma versão, confere o sha256 e guarda uma cópia. `yokai doctor` mostra qual cópia será usada. Veja [Sandboxes](/docs/yokai/sandbox#binários-linux).

## O que pode dar errado

- `koi: command not found` depois do instalador de shell. Adicione `~/.cargo/bin` ao `PATH` e abra um terminal novo.
- Uma etapa do `koi setup` falha. A tela marca a etapa, diz que as etapas seguintes não rodaram e mostra o motivo abaixo. Corrija a causa e rode `koi setup` de novo.

<Clip name="koi-setup-failure" />

Para os outros sintomas, como o agente não reconhecer `/junji` ou o doctor apontar versões diferentes, veja [Problemas de instalação](/docs/koi/troubleshooting).

Próximo passo: [Primeira execução](/docs/koi/quickstart).
