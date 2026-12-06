# O ciclo de Build

O Build é onde o código é escrito. Cada iteração é um turno do coder, depois os sensores e, se eles estiverem verdes, um turno do juiz. Ela se repete até nada bloquear ou o orçamento acabar.

## O que é o Build

O Build é o segundo ato de toda fase. A entrada dele é o plano da fase (a especificação) que o Plan escreveu. A saída é um veredito: `converged` ou `not-converged`. O Build nunca faz commit, nunca marca o cartão e nunca diz "done". Isso cabe ao Seal e à checagem do contrato.

Todo Build roda um coder e um juiz. Não há distribuição para vários trabalhadores nem estratégia a escolher.

## Uma iteração

1. Turno do coder. O agente lê o plano da fase, os guias e `.koi/run/FEEDBACK.md` e edita a árvore de trabalho. Ele não pode fazer commit nem editar o `FEEDBACK.md`.
2. Sensores. O Yokai roda cada script de `.koi/sensors/` na ordem dos nomes, na raiz do repositório. A primeira saída diferente de zero interrompe a rodada e indica o sensor.
3. Turno do juiz, só se todos os sensores passaram. Um turno de agente somente leitura lê o `git diff` contra o plano da fase e devolve os achados em JSON. Cada achado é `blocking` ou `nit`.

Se um sensor falhou ou o juiz apontou um achado bloqueante, o Yokai acrescenta os detalhes ao `FEEDBACK.md` e começa a próxima iteração. Se os sensores estão verdes e nada bloqueia, o Build devolve `converged`.

<figure class="diagram" aria-labelledby="dg-build-caption">
<figcaption id="dg-build-caption">Os sensores decidem, o juiz só pode vetar</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-build-caption">
<svg viewBox="0 0 560 232" width="560" height="232" role="img" aria-labelledby="dg-build-title dg-build-desc">
<title id="dg-build-title">Uma iteração do Build e suas duas saídas</title>
<desc id="dg-build-desc">O turno do coder edita a árvore e os sensores rodam. Se algum sensor ficar vermelho, a falha vai para FEEDBACK.md. Se todos ficarem verdes, o turno do juiz revisa o diff. Um achado bloqueante também vai para FEEDBACK.md. Sem achado bloqueante, o Build convergiu. FEEDBACK.md alimenta o próximo turno do coder.</desc>
<defs><marker id="dg-build-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="40" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="64">Turno do coder</text>
<path class="dg-line" d="M164 64H196" marker-end="url(#dg-build-head)"/>
<rect class="dg-box" x="200" y="40" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="64">Sensores</text>
<path class="dg-line" d="M364 64H396" marker-end="url(#dg-build-head)"/>
<text class="dg-note" x="380" y="24">tudo verde</text>
<rect class="dg-box" x="400" y="40" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="64">Turno do juiz</text>
<path class="dg-line" d="M248 92V164" marker-end="url(#dg-build-head)"/>
<text class="dg-note is-end" x="232" y="128">algum vermelho</text>
<path class="dg-line" d="M440 92V120H312V164" marker-end="url(#dg-build-head)"/>
<text class="dg-note" x="376" y="108">achado bloqueante</text>
<path class="dg-line" d="M520 92V164" marker-end="url(#dg-build-head)"/>
<text class="dg-note is-end" x="504" y="140">nada bloqueia</text>
<rect class="dg-box" x="200" y="168" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="192">FEEDBACK.md</text>
<rect class="dg-box is-solid" x="400" y="168" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="480" y="192">Convergiu</text>
<path class="dg-line" d="M196 192H80V92" marker-end="url(#dg-build-head)"/>
<text class="dg-note is-start" x="96" y="152">próxima iteração</text>
</svg>
</div>
</figure>

## Quem pode dizer sim

Só os sensores podem fazer o Build convergir. O juiz pode bloquear, mas nunca passa uma mudança por cima de um sensor vermelho. Ele nem roda enquanto um sensor está vermelho.

| Sinal | Pode fazer o Build convergir | Pode bloquear |
| --- | --- | --- |
| Um script de sensor | Sim, junto com os outros | Sim |
| Um achado bloqueante do juiz | Nunca | Sim |
| Um nit do juiz | Nunca | Não, só fica registrado |

Se o Yokai não consegue interpretar a saída do juiz, ele a mostra, mas não a trata como veto.

O juiz lê a linha `judge` de `CONTEXT.md › Skills` e usa os arquivos `SKILL.md` listados como critério de revisão. O coder lê a linha `coder` do mesmo jeito. Não confunda o juiz com o `/junji review`: o juiz olha o diff de uma iteração contra o plano de uma fase e grava no `FEEDBACK.md`. O `review` lê um pull request inteiro e acrescenta fases de correção ao quadro.

## Feedback e guias

Duas coisas orientam o coder.

- Os guias vêm antes de ele agir. São caminhos de arquivo ou instruções curtas listados em `build.guides`, no `.koi/yokai.yml`, como `docs/style.md`. Eles não mudam durante uma execução.
- O `FEEDBACK.md` vem depois de uma falha. Ele só recebe acréscimos, só o Yokai grava nele, e guarda a saída dos sensores e os achados do juiz das iterações anteriores. O prompt do coder manda o agente lê-lo primeiro e tratar cada item em aberto.

Um guia é diferente de uma skill. Uma skill é um `SKILL.md` do seu repositório que `CONTEXT.md › Skills` atribui a um papel.

## Orçamento

`build.max_iters` em `.koi/yokai.yml` limita as iterações por Build. Sem ele, o limite é 3. `max_iters: unlimited` tira o limite. `0` quer dizer nenhuma iteração. `yokai --max-iters 3` o substitui em uma execução.

Quando o orçamento acaba sem convergência, o Build devolve `not-converged` e deixa o `FEEDBACK.md` onde está. Com a recuperação ligada (o padrão), o Diagnose o lê e decide o que fazer. Com `recovery: false`, a execução para antes do Seal.

```yaml
# .koi/yokai.yml
build:
  max_iters: 5
  judge: true
  guides: [docs/style.md]
roles:
  judge:
    tier: high   # revisa com um modelo mais forte que o tier da fase
```

`build.judge: false` pula o turno do juiz. O modo de economia de tokens liga a revisão de novo, seja qual for essa configuração.

## Exemplo: duas iterações da P2

1. Iteração 1. O coder acrescenta `saveTasks` e `loadTasks`. O sensor `30-test.sh` falha: o teste de JSON salvo malformado lança um erro. O Yokai acrescenta a saída do teste ao `FEEDBACK.md`.
2. Iteração 2. O coder lê o feedback, envolve a leitura em um try/catch e cai para uma lista vazia. Os quatro sensores passam. O juiz devolve `[{"severity":"nit","file":"src/storage.ts","line":12,"message":"name the storage key as a constant"}]`. Um nit não bloqueia, então o Build converge.

O Yokai apaga o `FEEDBACK.md` e começa o Seal.

## O que pode dar errado

- O juiz nunca roda. É o esperado enquanto algum sensor está vermelho. Corrija primeiro a falha que os sensores apontam.
- As iterações repetem a mesma falha. Leia o `FEEDBACK.md`. Pode faltar um fato no plano, como uma fixture de que o teste precisa. O turno Diagnose da recuperação pode acrescentar uma orientação ao próximo Build.
- O juiz continua bloqueando por gosto. Ponha a regra em uma skill ou em um guia, para o coder segui-la desde a primeira iteração, ou ajuste o plano da fase.
- O Build para com o `FEEDBACK.md` presente e a recuperação desligada. Leia o arquivo, corrija o plano ou o código e inicie de novo.
