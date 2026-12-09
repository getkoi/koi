# A memória fica no repositório

Toda sessão do Koi começa com a janela de contexto vazia. Ela encontra o plano, o último resultado e o próximo passo em .koi/run/, faz uma unidade de trabalho e grava o que a sessão seguinte precisa. Esta página lista cada arquivo, quem grava e quando ele some.

A regra do Junji é curta: o sistema de arquivos é a memória durável, e a janela de contexto é um cache descartável. Uma sessão pode ser jogada fora a qualquer momento, porque a seguinte reconstrói a visão do projeto lendo `.koi/run/`.

É isso que deixa uma execução seguir sem você. Ninguém mantém um chat longo vivo. O `/junji goal` abre um subagente novo para cada fase, e o Yokai abre uma sessão nova de agente para cada turno.

<figure class="diagram" aria-labelledby="dg-handoff-caption">
<figcaption id="dg-handoff-caption">As sessões nunca falam entre si</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-handoff-caption">
<svg viewBox="0 0 560 280" width="560" height="280" role="img" aria-labelledby="dg-handoff-title dg-handoff-desc">
<title id="dg-handoff-title">Três sessões passam o trabalho adiante pelo repositório</title>
<desc id="dg-handoff-desc">A sessão 1 roda no Claude Code e grava o resultado no repositório. Depois o contexto dela é descartado. A sessão 2 roda no Codex: lê o repositório, continua e grava de volta. A sessão 3 é o Yokai, que faz o mesmo. As sessões não têm ligação direta; cada uma lê e grava na pasta .koi/run/ e no histórico Git.</desc>
<defs><marker id="dg-handoff-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="200" height="48" rx="4"/>
<text class="dg-label" x="100" y="48">Sessão 1 · Claude Code</text>
<rect class="dg-box" x="0" y="120" width="200" height="48" rx="4"/>
<text class="dg-label" x="100" y="144">Sessão 2 · Codex</text>
<rect class="dg-box" x="0" y="216" width="200" height="48" rx="4"/>
<text class="dg-label" x="100" y="240">Sessão 3 · Yokai</text>
<path class="dg-line is-dashed" d="M100 76V116" marker-end="url(#dg-handoff-head)"/>
<text class="dg-note is-start" x="116" y="96">contexto descartado</text>
<path class="dg-line is-dashed" d="M100 172V212" marker-end="url(#dg-handoff-head)"/>
<text class="dg-note is-start" x="116" y="192">contexto descartado</text>
<path class="dg-line" d="M204 48H356" marker-end="url(#dg-handoff-head)"/>
<text class="dg-note" x="280" y="32">grava o resultado</text>
<path class="dg-line" d="M204 144H356" marker-start="url(#dg-handoff-head)" marker-end="url(#dg-handoff-head)"/>
<text class="dg-note" x="280" y="128">lê, depois grava</text>
<path class="dg-line" d="M204 240H356" marker-start="url(#dg-handoff-head)" marker-end="url(#dg-handoff-head)"/>
<text class="dg-note" x="280" y="224">lê, depois grava</text>
<rect class="dg-box is-solid" x="360" y="24" width="200" height="240" rx="4"/>
<text class="dg-label is-reverse" x="460" y="132">Repositório</text>
<text class="dg-label is-reverse" x="460" y="156">.koi/run/ e Git</text>
</svg>
</div>
</figure>

Como o estado está no repositório, o agente e a máquina não importam. A mesma branch pode continuar no Codex em vez do Claude Code, ou em um runner de CI em vez do seu notebook.

## Duas pastas, duas durações

O Koi usa uma pasta fixa na raiz do repositório, com duas partes.

| Pasta | O que guarda | Quando some |
| --- | --- | --- |
| `.koi/` | A pasta do projeto: as configurações do Yokai, os scripts de sensor revisados e a receita da imagem de sandbox | Nunca. Ela sobrevive ao `consolidate` |
| `.koi/run/` | A pasta de trabalho de uma mudança: o plano, o quadro e todos os registros da execução | O `/junji consolidate` apaga a pasta no mesmo commit que adiciona o documento final |

As duas pastas vão para o Git de propósito. Uma execução fora do Git não continua em outra sessão nem em outra máquina.

<figure class="diagram" aria-labelledby="dg-files-caption">
<figcaption id="dg-files-caption">O que fica e o que sai</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-files-caption">
<svg viewBox="0 0 560 344" width="560" height="344" role="img" aria-labelledby="dg-files-title dg-files-desc">
<title id="dg-files-title">A pasta do projeto contém a pasta de trabalho</title>
<desc id="dg-files-desc">A pasta do projeto .koi/ é mantida entre um trabalho e outro. Ela guarda yokai.yml, a pasta sensors e o Dockerfile.sandbox. Dentro dela, a pasta de trabalho run/ é removida pelo consolidate. A pasta de trabalho guarda CONTEXT.md e o plano, BOARD.json com NOTES.md e a pasta phases, e os registros de ledger e sessões do Yokai.</desc>
<rect class="dg-box is-group" x="0" y="8" width="560" height="320" rx="4"/>
<text class="dg-note is-start" x="16" y="32">.koi/ · pasta do projeto, mantida</text>
<rect class="dg-box" x="16" y="88" width="200" height="48" rx="4"/>
<text class="dg-label" x="116" y="112">yokai.yml</text>
<rect class="dg-box" x="16" y="168" width="200" height="48" rx="4"/>
<text class="dg-label" x="116" y="192">sensors/*.sh</text>
<rect class="dg-box" x="16" y="248" width="200" height="48" rx="4"/>
<text class="dg-label" x="116" y="272">Dockerfile.sandbox</text>
<rect class="dg-box is-group" x="248" y="48" width="296" height="264" rx="4"/>
<text class="dg-note is-start" x="264" y="72">run/ · removida no consolidate</text>
<rect class="dg-box" x="264" y="88" width="264" height="48" rx="4"/>
<text class="dg-label" x="396" y="112">CONTEXT.md · PLAN.md</text>
<rect class="dg-box" x="264" y="168" width="264" height="48" rx="4"/>
<text class="dg-label" x="396" y="192">BOARD.json · NOTES.md · phases/</text>
<rect class="dg-box" x="264" y="248" width="264" height="48" rx="4"/>
<text class="dg-label" x="396" y="272">ledger.jsonl · sessions.jsonl</text>
</svg>
</div>
</figure>

## A estrutura completa

```text
.koi/
  yokai.yml               configurações do Yokai e da sandbox, impressões da revisão do gate
  sensors/*.sh            scripts de verificação revisados (opcionais para o Junji)
  Dockerfile.sandbox      receita da imagem do modo sandbox (opcional)
  sandbox-setup.sh        roda uma vez em cada sandbox nova (opcional)
  run/
    CONTEXT.md            fatos obrigatórios, skills, barra de verificação, diretrizes permanentes
    PLAN.md ou PLAN.html  o plano: problema, abordagem, decisões e motivos
    DESIGN.md             contrato visual, se você usou /junji design
    METHOD.md             protocolo de cada fase, copiado dos modelos do Junji
    BOARD.json            nextAction e os cartões das fases, em ordem
    NOTES.md              decisões que as próximas fases precisam conhecer
    phases/               um plano por fase, com a seção Outcome depois de pronta
    researches/           notas do /junji research
    designs/              notas do /junji design
    reviews/              notas do /junji review
    yokai.yml             configurações do Yokai só para este trabalho
    ledger.jsonl          uma linha por execução de fase: custo, resultado do gate, commits
    sessions.jsonl        uma linha por turno de agente
    FEEDBACK.md           achados dos sensores e do juiz durante o Build
    RECOVERY.md, saves/   índice e episódios de recuperação
    live-session.json     referência da sessão de agente em andamento
    session-reuse/        referências de sessão para a economia de tokens
```

Os arquivos marcados como opcionais só aparecem quando você usa o recurso. Uma execução feita só com o Junji não tem `yokai.yml`, ledger nem sensores.

## Quem grava cada arquivo

Cada arquivo tem um dono, o que impede duas ferramentas de disputarem o mesmo campo.

| Arquivo | Quem grava | Quando |
| --- | --- | --- |
| `CONTEXT.md` | Junji `begin` (fatos observados), `plan` e `grill` (decisões) | No começo do trabalho, e quando uma decisão muda |
| `PLAN.md` ou `PLAN.html` | Junji `plan`, `grill`, `iterate` | No planejamento |
| `METHOD.md` | Junji `begin`, que copia o arquivo | Uma vez |
| `BOARD.json` | Junji `refine`, `next`, `review`, `iterate`, e o Yokai em cada ato | Em toda fase |
| `NOTES.md`, `phases/` | Junji `next`, ou o agente nos turnos Plan e Seal do Yokai | Em toda fase |
| `.koi/yokai.yml`, `sensors/` | O setup do Yokai, ou a skill opcional `/yokai`, depois da sua aprovação | No setup |
| `.koi/run/yokai.yml` | Você, ou o setup do Yokai | Quando um trabalho precisa de configurações diferentes |
| `ledger.jsonl`, `sessions.jsonl`, `FEEDBACK.md`, `saves/` | Só o Yokai | Durante uma execução |
| Código do produto e commits | O agente | Em toda fase |

Só o Yokai grava o `FEEDBACK.md`. O agente lê o arquivo, mas nunca o edita.

## O que uma sessão nova lê

Uma sessão nova lê estes arquivos, nesta ordem, antes de tocar no código:

1. `BOARD.json`. O campo `nextAction` guarda o próximo comando, como `/junji next`. A lista `tasks` traz as fases em ordem, cada uma com um `status`.
2. `NOTES.md`. As decisões que seguem adiante: fatos de que uma fase posterior depende, como "a coluna de data é guardada como texto, converta no mapper".
3. `CONTEXT.md`. Os fatos obrigatórios: o que é o projeto, as decisões fechadas, as diretrizes permanentes, como "faça commit local, nunca faça push", e a barra de verificação.
4. `phases/phase-NN-<slug>.md` da fase em andamento. A seção Outcome registra o que a última sessão verificou.
5. `METHOD.md`. O protocolo de cada fase.

Uma sessão que executa uma fase não precisa do `PLAN.md`. O plano explica o porquê. O `CONTEXT.md` diz o que é obrigatório, e vence quando os dois discordam.

## A vida de um cartão no quadro

Cada fase é um cartão no `BOARD.json`:

```json
{
  "id": "P2",
  "title": "Persist tasks in localStorage",
  "status": "todo",
  "description": "Save tasks on change, load on start, recover from invalid stored data. depends_on: P1.",
  "gated": false
}
```

O campo `status` passa por cinco valores. O `next` do Junji e o Yokai gravam os mesmos valores pelo mesmo código de quadro (`koi board move`), então uma ferramenta pode continuar a fase que a outra começou.

<figure class="diagram" aria-labelledby="dg-card-caption">
<figcaption id="dg-card-caption">Um cartão passa por cinco estados</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-card-caption">
<svg viewBox="0 0 560 168" width="560" height="168" role="img" aria-labelledby="dg-card-title dg-card-desc">
<title id="dg-card-title">Status do cartão, de todo a done</title>
<desc id="dg-card-desc">O cartão começa como todo. Vira planning no ato Plan, building no ato Build e sealing no ato Seal, e depois done. Se o gate falhar depois do Seal, o cartão volta para todo e a próxima execução roda a fase de novo.</desc>
<defs><marker id="dg-card-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="80" height="48" rx="4"/>
<text class="dg-label" x="40" y="48">todo</text>
<path class="dg-line" d="M84 48H116" marker-end="url(#dg-card-head)"/>
<rect class="dg-box" x="120" y="24" width="80" height="48" rx="4"/>
<text class="dg-label" x="160" y="48">planning</text>
<path class="dg-line" d="M204 48H236" marker-end="url(#dg-card-head)"/>
<rect class="dg-box" x="240" y="24" width="80" height="48" rx="4"/>
<text class="dg-label" x="280" y="48">building</text>
<path class="dg-line" d="M324 48H356" marker-end="url(#dg-card-head)"/>
<rect class="dg-box" x="360" y="24" width="80" height="48" rx="4"/>
<text class="dg-label" x="400" y="48">sealing</text>
<path class="dg-line" d="M444 48H476" marker-end="url(#dg-card-head)"/>
<rect class="dg-box" x="480" y="24" width="80" height="48" rx="4"/>
<text class="dg-label" x="520" y="48">done</text>
<text class="dg-note" x="160" y="96">Plan</text>
<text class="dg-note" x="280" y="96">Build</text>
<text class="dg-note" x="400" y="96">Seal</text>
<path class="dg-line is-dashed" d="M520 76V136H40V80" marker-end="url(#dg-card-head)"/>
<text class="dg-note" x="280" y="152">gate vermelho após o Seal reabre o cartão</text>
</svg>
</div>
</figure>

Três detalhes importam na leitura de um quadro:

- **Fases com aprovação.** Um cartão com `"gated": true` não roda sem uma decisão humana. O `next` do Junji para e pergunta, e o Yokai para nele, a menos que você rode com `--allow-gated`. Configurar o Yokai nunca conta como essa aprovação.
- **O resultado substitui o escopo.** Quando uma fase termina, o Seal troca a `description` do cartão por um resultado verificado de uma ou duas linhas. O escopo original continua no arquivo da fase.
- **Tiers de modelo.** Depois da sua aprovação no setup, o Yokai acrescenta ao cartão um objeto `yokai`, como `{"model-tier": "high", "reason": "..."}`. O Junji nunca lê esse objeto, mas o mantém intacto em toda edição. Veja [Tiers de modelo](/docs/architecture/models).

Execuções antigas guardam o progresso em `.koi/run/BACKLOG.md`, com títulos como `### [todo] P2 - Persist tasks`. O Junji e o Yokai ainda leem esse formato. Se os dois arquivos existirem, as duas ferramentas param e pedem que você escolha.

## O ponteiro da próxima ação

O `nextAction` segue um caminho fixo: `begin`, `plan`, `refine`, depois `next` uma vez por fase, depois `consolidate`.

| Verbo | O que faz com o ponteiro |
| --- | --- |
| `research`, `design`, `grill`, `brief`, `goal` | Nada |
| `iterate` | Leva de `consolidate` de volta a `next`, depois de acrescentar fases |
| `review` | Põe em `/junji next`, só quando agenda correções |

Se você enviar `/junji` sem verbo, o Junji lê o `nextAction` e executa ou oferece esse comando.

## O que o consolidate mantém

Depois do `/junji consolidate`, o repositório tem um documento novo, no lugar que o `CONTEXT.md` registrou, e nenhuma `.koi/run/`. O ledger, os registros de sessão, as avaliações de fase e as configurações do trabalho saem da árvore. O histórico do Git ainda guarda tudo. Copie o `ledger.jsonl` antes se quiser os registros de custo fora do Git.

O próximo trabalho começa com `/junji begin`. Ele herda o `.koi/yokai.yml`, os sensores e a receita da sandbox. Ele precisa de avaliações de fase novas e começa uma contagem de custo nova.

## O que pode dar errado

| O que você vê | O que fazer |
| --- | --- |
| O quadro diz que a P1 terminou, mas o código não bate | Peça ao agente para rodar os comandos de verificação do `CONTEXT.md` e confira o último commit. Um teste que falha vale mais que o quadro |
| Dois cartões estão em andamento, com status diferente de `todo` e `done` | O `next` para. Deixe só um em andamento |
| O quadro sumiu | Confira a branch e a raiz do repositório. Se a execução foi consolidada, o resultado está na pasta de especificações e o histórico está no Git |
| `phases/`, `PLAN.md` ou `CONTEXT.md` estão na raiz do repositório ou direto em `.koi/` | Os caminhos são sempre `.koi/run/...`. Mova os arquivos e avise o agente |
| `.koi/` está no `.gitignore` | Remova a entrada, para a execução poder continuar em outro lugar |
| `BOARD.json` e `BACKLOG.md` existem ao mesmo tempo | Fique com o que a execução usa e apague o outro |
| O `consolidate` rodou por engano em uma execução sem ninguém olhando | Restaure `.koi/run/` pelo Git. O `METHOD.md` proíbe consolidar sem uma pessoa |
