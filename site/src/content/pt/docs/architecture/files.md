# O que fica em .koi/

.koi/ guarda as configurações que você reaproveita de uma mudança para a outra. .koi/run/ guarda uma mudança em andamento e é apagada quando você consolida. Esta página lista cada arquivo, quem o grava e quando ele some.

## Duas pastas, duas durações

O Koi usa uma pasta fixa na raiz do repositório. Ela tem duas partes com durações diferentes.

- `.koi/` é a pasta do projeto. Guarda o que não muda de um trabalho para outro: as configurações do Yokai, os scripts de sensor revisados e a receita da imagem da sandbox. Ela sobrevive ao `consolidate`.
- `.koi/run/` é a pasta de trabalho de um trabalho. Guarda o plano, o quadro e todos os registros da execução. `/junji consolidate` apaga tudo, com `git rm -r .koi/run/`, no mesmo commit que acrescenta o documento final.

As duas pastas entram no Git de propósito. Toda fase começa lendo essas pastas, então uma execução pode continuar em qualquer sessão, com qualquer agente, em qualquer máquina.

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
  yokai.yml               configurações do Yokai e da sandbox, impressões digitais da revisão do gate
  sensors/*.sh            scripts de verificação revisados (opcionais para o Junji)
  Dockerfile.sandbox      receita da imagem para o modo sandbox (opcional)
  sandbox-setup.sh        roda uma vez em cada sandbox nova (opcional)
  run/
    CONTEXT.md            fatos obrigatórios, skills, barra de verificação, diretrizes permanentes
    PLAN.md ou PLAN.html  o plano: problema, abordagem, decisões e motivos
    DESIGN.md             contrato visual, se você usou /junji design
    METHOD.md             protocolo de cada fase, copiado dos templates do Junji
    BOARD.json            nextAction e os cartões das fases em ordem
    NOTES.md              decisões que seguem adiante
    phases/               um plano por fase, com uma seção Outcome quando termina
    researches/           notas do /junji research
    designs/              notas do /junji design
    reviews/              notas do /junji review
    yokai.yml             configurações do Yokai só para este trabalho
    ledger.jsonl          uma linha por execução de fase: custo, resultado do gate, commits
    sessions.jsonl        uma linha por turno de agente
    FEEDBACK.md           achados dos sensores e do juiz durante o Build
    RECOVERY.md, saves/   índice e episódios de recuperação
    live-session.json     identificador da sessão de agente em andamento
    session-reuse/        identificadores de sessão para a economia de tokens
```

Os arquivos marcados como opcionais só aparecem quando você usa o recurso. Uma execução feita só com o Junji não tem `yokai.yml`, ledger nem sensores.

## Quem grava cada arquivo

| Arquivo | Gravado por | Quando |
| --- | --- | --- |
| `CONTEXT.md` | `begin` do Junji (fatos observados), `plan` e `grill` (decisões) | No começo do trabalho e quando uma decisão muda |
| `PLAN.md` / `PLAN.html` | `plan`, `grill`, `iterate` do Junji | No planejamento |
| `METHOD.md` | O `begin` do Junji o copia | Uma vez |
| `BOARD.json` | `refine`, `next`, `review`, `iterate` do Junji; o Yokai durante cada ato | Em toda fase |
| `NOTES.md`, `phases/` | O `next` do Junji, ou o agente nos turnos de Plan e Seal do Yokai | Em toda fase |
| `.koi/yokai.yml`, `sensors/` | O setup do Yokai, ou a skill auxiliar opcional `/yokai`, depois da sua aprovação | No setup |
| `.koi/run/yokai.yml` | Você, o setup do Yokai | Quando um trabalho precisa de configurações diferentes |
| `ledger.jsonl`, `sessions.jsonl`, `FEEDBACK.md`, `saves/` | Só o Yokai | Durante uma execução |

Só o Yokai grava o `FEEDBACK.md`. O agente o lê, mas nunca o edita.

## Onde fica o tier de modelo

Em um quadro JSON, o tier de modelo revisado fica no cartão, na chave opcional `yokai`:

```json
{
  "id": "P2",
  "title": "Persist tasks in localStorage",
  "status": "todo",
  "description": "...",
  "yokai": { "model-tier": "high", "reason": "Recovery touches shared state and reload behavior." }
}
```

O Junji nunca lê esse objeto, mas o preserva em toda edição. Execuções antigas em Markdown guardam a mesma escolha em `phases.P2.tier` e `phases.P2.reason`, no `.koi/run/yokai.yml`. Veja [Tiers de modelo](/docs/architecture/models).

## O que o consolidate mantém

Depois do `/junji consolidate`, o repositório tem um documento novo (por exemplo `specs/daylist.md`, no lugar que o `CONTEXT.md` registrou) e nenhuma `.koi/run/`. O ledger, os registros de sessão, as avaliações de fase e as configurações do trabalho saem da árvore. O histórico do Git ainda os tem. Copie o `ledger.jsonl` antes se quiser os registros de custo fora do Git.

O próximo trabalho começa com `/junji begin`. Ele herda o `.koi/yokai.yml`, os sensores e a receita da sandbox, precisa de avaliações de fase novas e começa uma contagem de custos nova.

## O que pode dar errado

- `phases/`, `PLAN.md` ou `CONTEXT.md` aparecem na raiz do repositório ou direto em `.koi/`. Os caminhos são sempre `.koi/run/...`. Mova-os e avise o agente.
- `.koi/` está no `.gitignore`. Remova a entrada. Uma execução que não está em commit não consegue continuar em outra sessão ou em outra máquina.
- Existem `BOARD.json` e `BACKLOG.md` ao mesmo tempo. Mantenha o que a execução realmente usa e apague o outro.
- O `consolidate` rodou por acidente durante uma execução sem supervisão. Restaure `.koi/run/` pelo Git. O `METHOD.md` proíbe consolidar sem uma pessoa.
