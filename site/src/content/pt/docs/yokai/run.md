# Executar fases

Comece uma execução com yokai ou yokai --once, defina limites para ela rodar sem ninguém olhando, continue depois de uma parada e leia o ledger para ver o que aconteceu.

## Comece

Na raiz de um projeto preparado:

```bash
yokai --once     # executa uma fase e sai
yokai            # executa fases até uma parada ou o fim do quadro
```

Sem `--once`, o Yokai segue sozinho, uma fase depois da outra. Você não precisa ficar olhando. Quando precisa de você, ele para e mostra o motivo. Para rodar sem o cockpit, num servidor ou no CI, acrescente `--headless` ou veja [Rodar sozinho](/docs/koi/autonomous).

Quando os tiers usam modelos diferentes, cada cartão não concluído precisa de um tier revisado. O gate precisa de uma revisão que bata com os scripts atuais. Se faltar algum dos dois, uma execução interativa abre o [setup](/docs/yokai/preparation). Com `--headless`, ela para com uma mensagem.

O Yokai para em um cartão com `"gated": true`. Para autorizar fases com aprovação só nesta execução:

```bash
yokai --allow-gated
```

As diretrizes permanentes do `CONTEXT.md` continuam valendo. Nada do que você faz no setup conta como essa autorização.

## Limites para uma execução

```bash
yokai --max-iters 3        # iterações de Build por fase
yokai --max-cost 5.00      # para antes de um turno quando gastar US$ 5
yokai --max-tokens 2000000 # o mesmo, em tokens, quando o agente não informa custo
```

Os tetos de custo e de tokens só existem como flags. Antes de cada turno, o Yokai soma o ledger e para se o teto foi atingido. Um turno que já está rodando pode passar do teto. Deixe as duas de fora para não ter teto.

`--max-iters` substitui o `build.max_iters` das configurações. A ordem é: padrões internos, depois `.koi/yokai.yml`, depois `.koi/run/yokai.yml`, depois as flags.

## Fixe um agente para uma execução

```bash
yokai --agent claude --model opus --effort high
```

Essas flags montam um candidato para todos os turnos e ignoram as listas de tiers. Deixe-as de fora para usar os [tiers](/docs/architecture/models).

## Sem pedidos de permissão

Atenção: o agente age sem pedir confirmação. O Yokai foi feito para execuções sem supervisão, então a rede de segurança é o gate e o Git, não os prompts. Use uma [sandbox](/docs/architecture/sandbox) ou um branch descartável se isso preocupa você. Turnos só de leitura (o juiz, o diagnóstico) só podem ler, buscar e fazer fetch.

Não há configuração de permissão. Se um script ainda passa `--permission`, tire a flag: o Yokai não a aceita mais. Uma chave `permission:` que sobrou no `yokai.yml` é ignorada com um aviso e some na próxima vez que o setup salvar. Veja [Segurança e privacidade](/docs/koi/security).

## Como um turno pode terminar

Todo turno do agente termina com um motivo de parada. O Yokai age sobre ele sem perguntar ([ADR-0070](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0070-stop-reason-policy.md)):

| Parada | O que acontece |
| --- | --- |
| Terminou (`end_turn`) | O turno está pronto |
| Limite de saída ou de requisições (`max_tokens`, `max_turn_requests`) | O Yokai pede que o agente continue na mesma sessão, no máximo duas vezes. Se ainda ficar parcial, o turno falha com o motivo |
| Recusa | O Yokai tenta uma vez o próximo candidato da faixa, numa sessão nova. Uma segunda recusa, ou a falta de outro candidato, para a execução com o motivo. Nenhuma verificação roda e nenhum reparo é gasto |
| Cancelado | Você parou. A execução fica estacionada e `r` retoma |
| Precisa de login | A execução para na hora, com os métodos de login do agente e como entrar. Sem nova tentativa e sem passar para outro agente |
| Adaptador ausente, caiu ao iniciar, protocolo errado, tempo esgotado | O candidato é pulado com esse motivo e o próximo roda |

O `.koi/run/sessions.jsonl` registra o motivo de parada de cada turno e o título que o agente deu à sessão.

## Pare uma execução

`x` no cockpit para a fase em andamento. Quando o agente está no meio de um turno, o Yokai envia `session/cancel` e mostra `stopping…` por até 11 segundos enquanto o agente para com cuidado. A sessão fica guardada, então `r` continua de onde parou. Aperte `x` de novo para encerrar o agente na hora. Sair funciona igual: o cockpit fica aberto até o agente parar, e `q` de novo força ([ADR-0071](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0071-graceful-abort.md)).

No modo headless, fechar o pipe de saída (`yokai --headless | head`) para a execução do mesmo jeito: o Yokai imprime um aviso no stderr, espera até 11 segundos pelo agente e sai com status 141.

## Depois de uma parada

A execução continua a partir dos arquivos no disco, então uma parada não perde nada que já foi verificado. Se você parou uma fase com `x`, aperte `r` no cockpit. Depois de um HALT, corrija a causa e rode de novo. Se fechou o terminal ou a máquina reiniciou, rode `yokai` de novo no mesmo repositório. Ele lê o status do cartão: um cartão `building` continua no Build, um cartão `sealing` continua no Seal. Um turno de agente interrompido pode se religar à sessão dele por meio de `.koi/run/live-session.json`.

Não existe flag `--resume`. Rodar de novo é o que faz a execução continuar. Veja [Quando a execução para](/docs/koi/resume).

## Sessões e economia de tokens

Por padrão, cada turno de agente ganha uma sessão nova e lê do disco o que precisa. Com a economia de tokens, uma fase mantém duas sessões: uma para planejar, codificar e selar, outra para as revisões. A última tela do `yokai setup` pergunta se você quer usá-la; as flags valem para uma execução.

```bash
yokai --token-savings      # nesta execução
yokai --no-token-savings   # anula um true salvo
```

A economia de tokens sempre roda o juiz e proíbe o agente de delegar a subagentes. A fase seguinte começa sessões novas. Veja [Configurar o Yokai](/docs/yokai/configuration#economia-de-tokens).

## Veja o que aconteceu

`.koi/run/ledger.jsonl` tem uma linha por execução de fase:

```json
{"phase":"P2","agent":"claude","model":"sonnet","session_id":"...","tokens":131526,"cost_usd":0.41,"gate_passed":true,"advanced":true,"commit_made":true,"head_before":"07fe780...","head_after":"7e534a0...","ended_at_unix":1790357649}
```

Linhas de skip (`"kind": "skip"`) registram um candidato que não conseguiu abrir sessão. Os totais as ignoram.

```bash
jq -r 'select(.kind != "skip") | "\(.phase) gate=\(.gate_passed) commit=\(.commit_made) $\(.cost_usd // 0)"' .koi/run/ledger.jsonl
jq -s 'map(select(.kind != "skip") | .cost_usd // 0) | add' .koi/run/ledger.jsonl
```

`.koi/run/sessions.jsonl` tem uma linha por turno de agente, com o ato, a iteração e o papel. O `consolidate` apaga os dois arquivos. Copie-os antes se quiser guardá-los fora do Git.

No modo headless, o código de saída diz o resultado: `0` quando a execução avançou ou terminou, `2` em uma parada. O Yokai não manda notificações. Se quiser um alerta, ligue o código de saída ao seu ([receitas](/docs/koi/autonomous#receitas)).

## O que pode dar errado

| Mensagem ou sintoma | O que fazer |
| --- | --- |
| A verificação inicial falha ao iniciar | Rode `yokai doctor --probe` |
| Avaliação de fase ausente ou incompleta | Aprove o tier e o motivo no `yokai setup` |
| Parada em uma fase com aprovação | Esperado. Revise a fase e use `--allow-gated` se aprovar |
| `cost ceiling reached` | Aumente ou retire `--max-cost` / `--max-tokens` |
| `recovery did not resolve <fase> after 3 cycle(s)` | Leia `.koi/run/saves/` e o `FEEDBACK.md`, corrija o plano ou o código e rode de novo |
| Todos os candidatos pulados | Corrija o login ou a cota do agente, ou espere `retry_after_secs` (3600 por padrão) |
| Gate vermelho em toda fase | Rode cada sensor manualmente. Veja [Sensores](/docs/yokai/sensors) |

Mais em [Diagnóstico da execução](/docs/yokai/troubleshooting).
