# Rodar as fases

Inicie uma execução com yokai ou yokai --once, defina limites para ela rodar sem ninguém olhando, continue depois de uma parada e leia o ledger para ver o que aconteceu.

## Comece

Na raiz do repositório de um projeto preparado:

```bash
yokai --once     # roda uma fase e sai
yokai            # roda as fases até uma parada ou o fim do quadro
```

Sem `--once`, o Yokai passa de uma fase à seguinte sozinho. Quando precisa de você, ele para e mostra o motivo.

<figure class="diagram" aria-labelledby="dg-run-caption">
<figcaption id="dg-run-caption">Três jeitos de uma execução pausar ou terminar</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-run-caption">
<svg viewBox="0 0 560 200" width="560" height="200" role="img" aria-labelledby="dg-run-title dg-run-desc">
<title id="dg-run-title">Como uma execução pausa ou termina</title>
<desc id="dg-run-desc">Uma execução em andamento pode ficar parada, parar com um HALT ou terminar. Uma execução parada é retomada com a tecla r. Depois de um HALT, corrija a causa e rode de novo. Uma execução concluída é encerrada com junji consolidate.</desc>
<defs><marker id="dg-run-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box is-solid" x="200" y="16" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="40">Em execução</text>
<path class="dg-line" d="M280 68V96H80V116" marker-end="url(#dg-run-head)"/>
<path class="dg-line" d="M280 96V116" marker-end="url(#dg-run-head)"/>
<path class="dg-line" d="M280 96H480V116" marker-end="url(#dg-run-head)"/>
<rect class="dg-box" x="0" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="144">Parada</text>
<rect class="dg-box" x="200" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="144">HALT</text>
<rect class="dg-box" x="400" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="144">Concluída</text>
<text class="dg-note" x="80" y="184">r retoma</text>
<text class="dg-note" x="280" y="184">corrija a causa e rode de novo</text>
<text class="dg-note" x="480" y="184">/junji consolidate</text>
</svg>
</div>
</figure>

Se falta a revisão dos sensores ou o tier de uma fase, uma execução interativa abre o [setup](/docs/yokai/preparation). Para rodar sem o cockpit, em um servidor ou no CI, acrescente `--headless`. [Execução autônoma](/docs/koi/autonomous) trata desse modo e dos códigos de saída.

## Flags para uma execução

| Flag | O que faz |
| --- | --- |
| `--allow-gated` | Autoriza fases com aprovação nesta execução. Sem ela, o Yokai para em um cartão com `"gated": true`. Nada do que você faz no setup vale como essa autorização, e as diretrizes permanentes do `CONTEXT.md` continuam valendo |
| `--max-iters 3` | Iterações de Build por fase. Vence o `build.max_iters` |
| `--max-cost 5.00` | Para antes de um turno quando a execução já gastou US$ 5 |
| `--max-tokens 2000000` | O mesmo, em tokens, para agentes que não informam custo |
| `--agent claude --model opus --effort high` | Fixa um candidato para todos os turnos e pula as [listas de tier](/docs/architecture/models) |
| `--token-savings`, `--no-token-savings` | Liga ou desliga a [economia de tokens](#sessões-e-economia-de-tokens) nesta execução |

Os tetos de custo e de tokens só existem como flags. Antes de cada turno, o Yokai soma o ledger e para se o teto foi atingido, então um turno que já está rodando pode passar dele. Sem as duas flags, não há teto.

O agente age sem pedir confirmação, e nenhuma configuração muda isso. A rede de segurança é o gate e o Git, então use uma [sandbox](/docs/yokai/sandbox) ou uma branch descartável se isso preocupa você. [Segurança e privacidade](/docs/koi/security) traz os detalhes.

## Pare uma execução

O `x` no cockpit para a fase em andamento. Se o agente está no meio de um turno, o Yokai envia `session/cancel` e mostra `stopping…` por até 11 segundos, enquanto o agente para com cuidado. A sessão fica guardada, então o `r` continua de onde parou. Aperte `x` de novo para encerrar o agente na hora.

Sair funciona do mesmo jeito: o cockpit fica aberto até o agente parar, e `q` de novo força a saída.

No modo headless, fechar o pipe de saída (`yokai --headless | head`) para a execução do mesmo jeito. O Yokai imprime um aviso no stderr, espera até 11 segundos pelo agente e sai com status 141.

## Depois de uma parada

A execução continua a partir dos arquivos no disco, então uma parada não perde nada que já foi verificado. Não existe flag `--resume`: rodar de novo é o que faz a execução continuar.

| O que aconteceu | O que fazer |
| --- | --- |
| Você parou uma fase com `x` | Aperte `r` no cockpit |
| A execução parou com um HALT | Corrija a causa e rode de novo. [Consertar uma execução](/docs/koi/resume) mostra o caminho |
| O terminal fechou ou a máquina reiniciou | Rode `yokai` de novo no mesmo repositório |

O Yokai lê o status do cartão para saber onde está: um cartão `building` continua no Build, e um cartão `sealing` continua no Seal. Um turno interrompido pode se reconectar à sessão pelo `.koi/run/live-session.json`.

## Como um turno pode terminar

Todo turno do agente termina com um motivo de parada, e o Yokai age sobre ele sem perguntar.

| Parada | O que acontece |
| --- | --- |
| Terminou (`end_turn`) | O turno está pronto |
| Limite de saída ou de requisições (`max_tokens`, `max_turn_requests`) | O Yokai pede que o agente continue na mesma sessão, no máximo duas vezes. Se o trabalho ainda ficar parcial, o turno falha com o motivo |
| Recusa | O Yokai tenta uma vez o próximo candidato da faixa, em uma sessão nova. Uma segunda recusa, ou a falta de outro candidato, para a execução com o motivo. Nenhuma verificação roda e nenhum reparo é gasto |
| Cancelado | Você parou. A execução fica estacionada, e o `r` retoma |
| Precisa de login | A execução para na hora, com os métodos de login do agente e como entrar. Não há nova tentativa nem troca de agente |
| Adaptador ausente, caiu ao iniciar, protocolo errado, tempo esgotado | O candidato é pulado com esse motivo, e o próximo roda |

O `.koi/run/sessions.jsonl` registra o motivo de parada de cada turno e o título que o agente deu à sessão.

## Sessões e economia de tokens

Por padrão, cada turno de agente ganha uma sessão nova e lê do disco o que precisa. Com a economia de tokens, uma fase mantém duas sessões: uma para planejar, codificar e fechar, e outra para as revisões. A última tela do `yokai setup` pergunta se você quer usar.

[Configurar o Yokai](/docs/yokai/configuration#economia-de-tokens) lista o que o modo muda.

## Veja o que aconteceu

O `.koi/run/ledger.jsonl` tem uma linha por execução de fase:

```json
{"phase":"P2","agent":"claude","model":"sonnet","session_id":"...","tokens":131526,"cost_usd":0.41,"gate_passed":true,"advanced":true,"commit_made":true,"head_before":"07fe780...","head_after":"7e534a0...","ended_at_unix":1790357649}
```

As linhas de skip (`"kind": "skip"`) registram um candidato que não conseguiu abrir uma sessão, e os totais as ignoram.

```bash
jq -r 'select(.kind != "skip") | "\(.phase) gate=\(.gate_passed) commit=\(.commit_made) $\(.cost_usd // 0)"' .koi/run/ledger.jsonl
jq -s 'map(select(.kind != "skip") | .cost_usd // 0) | add' .koi/run/ledger.jsonl
```

O `.koi/run/sessions.jsonl` tem uma linha por turno de agente, com o ato, a iteração e o papel. O `consolidate` apaga os dois arquivos, então copie antes se quiser guardá-los fora do Git.

## O que pode dar errado

| Mensagem ou sintoma | O que fazer |
| --- | --- |
| A checagem inicial falha ao rodar | Rode `yokai doctor --probe` |
| Avaliação de fase ausente ou incompleta | Aprove o tier e o motivo no `yokai setup` |
| Parada em uma fase com aprovação | É o esperado. Revise a fase e use `--allow-gated` se aprovar |
| `cost ceiling reached` | Aumente ou tire o `--max-cost` ou o `--max-tokens` |
| `recovery did not resolve <phase> after 3 cycle(s)` | Leia `.koi/run/saves/` e o `FEEDBACK.md`, corrija o plano ou o código e rode de novo |
| Todos os candidatos foram pulados | Corrija o login ou a cota do agente, ou espere o `retry_after_secs` (3600 por padrão) |
| Gate vermelho em toda fase | Rode cada sensor manualmente. Veja [Sensores](/docs/yokai/sensors) |
| Um script falha em `--permission` | A flag foi removida, e o Yokai a recusa como opção desconhecida. Tire a flag dos seus scripts |

[Problemas na execução](/docs/yokai/troubleshooting) tem todas as mensagens.
