# next

Uma chamada executa uma fase do começo ao fim: planeja, implementa, roda todas as verificações, registra o resultado e faz o commit. Ela nunca começa a fase seguinte.

## Quando usar

Use depois do `refine`, quando houver cartões no quadro e uma barra de verificação no `CONTEXT.md`. Rode uma vez por fase, em um chat novo a cada vez se quiser. Digitar "faça a próxima tarefa" também o executa. Para as fases restantes rodarem sozinhas, use o [`goal`](/docs/junji/goal) ou o [Yokai](/docs/koi/autonomous).

## Como funciona

1. Carrega o estado. O Junji lê `CONTEXT.md`, `BOARD.json`, `NOTES.md`, `METHOD.md` e `DESIGN.md`, se existir, e pega a fase em andamento ou o primeiro cartão `todo`. Um cartão com aprovação para aqui e pergunta a você.
2. Pesquisa da fase. Lê os arquivos de origem que a fase cita.
3. Plano da fase. Grava `.koi/run/phases/phase-NN-<slug>.md` com uma lista "Explicitly out" e passos numerados, e põe o cartão em `planning`. Um arquivo de fase que já existe é reaproveitado.
4. Implementação. Põe o cartão em `building` e muda só o que a fase precisa. Ideias fora da fase entram no plano como pendências.
5. Verificação. Roda cada comando da barra de verificação na pasta dele. Todos precisam sair com 0. Uma falha deixa o cartão em `building`. A barra nunca é afrouxada.
6. Registro. Põe o cartão em `sealing` e depois em `done` com um resultado curto, leva para o `NOTES.md` os fatos de que as próximas fases precisam, acrescenta um Outcome ao arquivo da fase e atualiza o `nextAction`.
7. Commit. Um commit convencional, respeitando diretrizes permanentes como "nunca faça push".

`--subagent` pede ao agente um filho isolado para executar a fase. O filho relê `.koi/run/`, e a sua janela só recebe o relato dele.

## Exemplo

```text
/junji next
```

O relato começa pela posição: `Phase 2 of 4 — Persist tasks`, `Next action: /junji next`. Depois vem o resultado, como "as quatro verificações passam".

## O que pode dar errado

- Uma verificação falha. A fase fica aberta e nada entra em commit. Corrija a causa e rode `next` de novo.
- A fase tem aprovação. Aprove no chat se for essa a sua intenção. Configurar o Yokai não conta como aprovação.
- Dois cartões estão em andamento. O `next` pede que você deixe só um.
- O agente quer corrigir algo ao lado. Ele deve registrar como pendência, não fazer. Aponte a lista "Explicitly out".

## Próximas cartas

- [![](/art/verbs/brief-card.webp) brief · Experimentar a entrega](/docs/junji/brief)
- [![](/art/verbs/review-card.webp) review · Revisar a branch](/docs/junji/review)
