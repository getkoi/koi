# Como uma fase roda

O Yokai executa toda fase em três atos: Plan, Build e Seal. O Build repete um ciclo de coder, sensores e juiz. Depois, quatro fatos no disco decidem se a fase terminou.

O supervisor do Yokai é um ciclo: ele escolhe a próxima fase, executa, confere o resultado e decide se continua, para ou termina. Ele não sabe como o código deve ficar. Esse conhecimento está no agente e nos arquivos de `.koi/run/`.

O supervisor nunca edita o código do produto. Ele envia prompts ao agente, um turno por vez, pelo [Tori](/docs/architecture/tori). Por padrão, cada turno ganha uma sessão nova, então o agente parte do que está no disco. A [economia de tokens](/docs/yokai/configuration#economia-de-tokens) reaproveita duas sessões por fase.

Esta página acompanha uma fase do guia do Daylist: a P2, "Persist tasks in localStorage".

## Plan, Build, Seal

O supervisor grava o status do cartão antes de cada ato, então uma nova execução sabe de onde retomar.

| Ato | Status do cartão | O que acontece |
| --- | --- | --- |
| Plan | `planning` | Um turno de agente grava `.koi/run/phases/phase-02-<slug>.md`: o objetivo, uma lista "Explicitly out" e uma abordagem numerada. Ele não toca no código. Se o arquivo da fase já existe, o Yokai pula este ato |
| Build | `building` | Um ciclo de turnos do coder, rodadas de sensores e turnos do juiz, até a mudança convergir ou o orçamento de iterações acabar |
| Seal | `sealing` | Um turno de agente registra o resultado verificado no cartão, marca `done`, atualiza o `NOTES.md` e a seção Outcome do arquivo da fase, define o `nextAction` e faz um commit convencional |

<figure class="diagram" aria-labelledby="dg-acts-caption">
<figcaption id="dg-acts-caption">A fase termina na checagem do contrato</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-acts-caption">
<svg viewBox="0 0 560 200" width="560" height="200" role="img" aria-labelledby="dg-acts-title dg-acts-desc">
<title id="dg-acts-title">Plan, Build, Seal e a checagem do contrato</title>
<desc id="dg-acts-desc">Plan leva ao Build, o Build ao Seal e o Seal à checagem do contrato. Quando os quatro fatos do contrato conferem, o supervisor passa para a próxima fase. Quando o Build não converge, ou uma checagem falha, a fase vai para a recuperação, que pode conceder outro Build.</desc>
<defs><marker id="dg-acts-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="96" height="48" rx="4"/>
<text class="dg-label" x="48" y="48">Plan</text>
<path class="dg-line" d="M100 48H124" marker-end="url(#dg-acts-head)"/>
<rect class="dg-box" x="128" y="24" width="96" height="48" rx="4"/>
<text class="dg-label" x="176" y="48">Build</text>
<path class="dg-line" d="M228 48H252" marker-end="url(#dg-acts-head)"/>
<rect class="dg-box" x="256" y="24" width="96" height="48" rx="4"/>
<text class="dg-label" x="304" y="48">Seal</text>
<path class="dg-line" d="M356 48H380" marker-end="url(#dg-acts-head)"/>
<rect class="dg-box is-solid" x="384" y="24" width="176" height="48" rx="4"/>
<text class="dg-label is-reverse" x="472" y="48">Checagem do contrato</text>
<path class="dg-line" d="M520 76V132" marker-end="url(#dg-acts-head)"/>
<text class="dg-note is-end" x="504" y="104">tudo confere</text>
<rect class="dg-box" x="384" y="136" width="176" height="48" rx="4"/>
<text class="dg-label" x="472" y="160">Próxima fase</text>
<path class="dg-line is-dashed" d="M176 76V132" marker-start="url(#dg-acts-head)" marker-end="url(#dg-acts-head)"/>
<text class="dg-note is-start" x="192" y="104">não convergiu · novo Build</text>
<path class="dg-line is-dashed" d="M400 76V160H308" marker-end="url(#dg-acts-head)"/>
<text class="dg-note is-start" x="316" y="176">falha</text>
<rect class="dg-box" x="128" y="136" width="176" height="48" rx="4"/>
<text class="dg-label" x="216" y="160">Recuperação</text>
</svg>
</div>
</figure>

## Por dentro do Build

A entrada do Build é o plano da fase. A saída é um veredito: `converged` ou `not-converged`. O Build nunca faz commit, nunca marca o cartão e nunca diz "pronto". Todo Build roda um coder e um juiz.

Uma iteração tem três passos:

1. **Turno do coder.** O agente lê o plano da fase, os guias e o `.koi/run/FEEDBACK.md`, e depois edita a árvore de trabalho. Ele não pode fazer commit.
2. **Sensores.** O Yokai roda todos os scripts de `.koi/sensors/` na ordem dos nomes. A primeira saída diferente de zero interrompe a rodada e aponta o sensor.
3. **Turno do juiz**, só se todos os sensores passaram. Um turno somente leitura compara o `git diff` com o plano da fase e devolve os achados em JSON. Cada achado é `blocking` ou `nit`.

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

### Quem pode dizer sim

Só os sensores deixam o Build convergir. O juiz pode bloquear, mas nunca roda enquanto um sensor está vermelho.

| Sinal | Deixa o Build convergir | Bloqueia |
| --- | --- | --- |
| Um script de sensor | Sim, junto com os outros | Sim |
| Um achado bloqueante do juiz | Nunca | Sim |
| Um `nit` do juiz | Nunca | Não, ele só fica registrado |

Se o Yokai não consegue interpretar a saída do juiz, ele mostra a saída, mas não a trata como veto.

O juiz não é o `/junji review`. O juiz olha o diff de uma iteração contra o plano de uma fase. O `review` lê uma branch inteira e acrescenta fases de correção ao quadro.

### O que orienta o coder

- **Guias** vêm antes de ele agir. São caminhos de arquivo ou instruções curtas em `build.guides`, no `.koi/yokai.yml`, como `docs/style.md`.
- **Skills** são arquivos `SKILL.md` que o `CONTEXT.md › Skills` atribui a um papel. O coder segue a linha `coder`, e o juiz usa a linha `judge` como critério de revisão.
- **O `FEEDBACK.md`** vem depois de uma falha. Ele só recebe acréscimos, só o Yokai grava nele, e o coder precisa tratar primeiro cada item sem solução.

### O orçamento

O `build.max_iters` limita as iterações de cada Build. O padrão é 3, `unlimited` remove o limite e `yokai --max-iters 3` vale por uma execução.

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

`build.judge: false` pula o turno do juiz, embora o modo de economia de tokens religue a revisão. Quando o orçamento acaba, o Build devolve `not-converged` e deixa o `FEEDBACK.md` no lugar para a [recuperação](/docs/architecture/recovery).

## O contrato

A mensagem do agente no fim do Seal não conta. Depois do Seal, o supervisor confere quatro fatos, nesta ordem:

1. **O cartão avançou.** O status da P2 é `done`.
2. **Existe um commit novo.** O `HEAD` mudou desde o começo da fase.
3. **O gate está verde.** Todo script de `.koi/sensors/` sai com 0. Se o Seal deixou os arquivos do produto exatamente como o Build verificou, o Yokai reaproveita o resultado verde do Build.
4. **A árvore está limpa.** Nada que a fase tocou ficou sem commit.

Se os quatro se confirmam, o supervisor segue. Se o cartão não avançou, ele tenta a fase mais uma vez, e uma segunda falha seguida é um travamento. Qualquer outra falha vai para a recuperação, ou para a execução quando a recuperação está desligada.

O `done` do Seal é provisório. Se o gate fica vermelho depois do Seal, o supervisor reabre o cartão como `todo` e restaura o `nextAction`, então a próxima execução refaz a fase em vez de pulá-la. [Verificação no disco](/docs/architecture/verification) detalha o gate.

## Credenciais fora do commit

O koi não filtra segredos. Em vez disso, os prompts lembram os agentes em quatro pontos de toda fase. Cada camada olha só as mudanças desta fase e só procura credenciais: tokens, chaves, senhas. Quando o `gitleaks` está no `PATH`, os agentes o usam em modo redact, então o valor nunca aparece na saída.

| Camada | O que faz |
| --- | --- |
| Coder, Fix e Repair | Citam um segredo pelo nome da variável, nunca pelo valor, e conferem as próprias mudanças antes de cada turno terminar |
| Juiz | Trata uma credencial em uma linha adicionada, ou em um arquivo novo, como achado bloqueante. Ele informa o arquivo, a linha e o tipo de segredo, nunca o valor |
| Seal | Confere as mudanças preparadas antes de marcar `done`. Um arquivo como `.env` fica fora do commit e entra no `.gitignore`. Um valor colado no código segura o commit: o cartão fica em `sealing` e o achado vai para o `FEEDBACK.md` |
| Recuperação | Nunca faz commit por cima desse achado. O Diagnose concede outro Build, orientado a remover o valor |

Quando o Seal segura um commit, o cartão não avançou, então o contrato conta uma falha. O supervisor tenta o Seal mais uma vez, depois a recuperação devolve a fase ao Build, e o Seal seguinte faz o commit. A execução só para se a recuperação chegar aos limites ou estiver desligada.

Isso é influência sobre um agente, não uma garantia. [Segurança e privacidade](/docs/koi/security#a-checagem-de-segredos) diz o que ainda precisa de um scanner determinístico.

## Exemplo: a P2 do começo ao commit

1. **Plan.** O agente grava `phase-02-persistence.md`.
2. **Build, iteração 1.** O coder adiciona `saveTasks` e `loadTasks`. O sensor `30-test.sh` falha, porque o teste de JSON salvo malformado lança um erro. O Yokai acrescenta a saída ao `FEEDBACK.md`.
3. **Build, iteração 2.** O coder envolve a leitura em um try/catch e volta para uma lista vazia. Os quatro sensores passam. O juiz devolve um `nit`, que não bloqueia, então o Build converge.
4. **Seal.** O Yokai apaga o `FEEDBACK.md`, e o agente marca o cartão e faz o commit.

Depois que o contrato passa, o repositório tem:

- Um commit como `feat(storage): persist tasks and recover from invalid data`.
- O cartão da P2 com `"status": "done"` e um resultado de uma linha. O `nextAction` continua `/junji next`, porque a P3 está em `todo`.
- Uma seção Outcome no arquivo da fase.
- Uma linha nova em `.koi/run/ledger.jsonl`, aqui com os hashes encurtados e alguns campos omitidos:

```json
{"phase":"P2","agent":"claude","model":"sonnet","tokens":131526,"cost_usd":0.41,"gate_passed":true,"advanced":true,"commit_made":true,"head_before":"07fe780…","head_after":"7e534a0…"}
```

## Se a execução parar

Abra o mesmo checkout e rode `yokai`. O supervisor lê o status do cartão: se a P2 estava em `building`, ele retoma o Build, e se estava em `sealing`, retoma o Seal. Um turno interrompido pode se reconectar à sessão do agente pelo `.koi/run/live-session.json`.

## O que pode dar errado

| Mensagem ou sintoma | O que significa |
| --- | --- |
| `phase P2 marked done but produced no commit` | O agente marcou o cartão, mas não fez commit. Com a recuperação ligada, o Repair faz o commit se o gate estiver verde |
| `gate red after phase P2 (sensor 30-test, ...)` | O Seal mudou o código do produto, ou um teste é instável. O cartão voltou para `todo`. Corrija a causa e rode de novo |
| `phase P2 left uncommitted changes` | Uma saída de build ou uma pasta de dependências ficou na árvore. O Repair a põe no `.gitignore` quando ela é claramente regenerável |
| `phase P2 made no progress in 2 runs` | A fase travou. Se o `FEEDBACK.md` tem `## Seal: possible secret`, o Seal segurou o commit por uma credencial e a recuperação devolve a fase ao Build. Nos outros casos o Diagnose lê a falha, e se ele não resolver, divida a fase com `/junji refine` |
| O juiz nunca roda | É o esperado enquanto um sensor está vermelho. Corrija primeiro o que os sensores apontam |
| As iterações repetem a mesma falha | Leia o `FEEDBACK.md`. Pode faltar um fato no plano, como um fixture de que o teste precisa |
| O juiz bloqueia por gosto | Ponha a regra em uma skill ou em um guia, para o coder seguir desde a primeira iteração |
