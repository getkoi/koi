# Deixar um agente cuidar das paradas

Coloque seu agente de código na frente de uma execução headless com o /yokai steer: ele inicia o yokai --json, espera e, a cada parada, pergunta a você, corrige a causa ou para, conforme o código da parada.

## Quando você precisa

Uma execução headless para quando precisa de uma pessoa, e o Koi não manda notificação. Seu agente de código talvez já tenha as ferramentas para falar com você: chat, tickets, e-mail. Com o `/yokai steer`, esse agente inicia a execução, espera ela sair e age a cada parada. Ele é chamado de agente steer.

O Yokai continua executando as fases e conferindo cada uma. O agente steer só age entre uma execução e outra. Ele corrige causas e repassa as suas decisões. Ele nunca muda as verificações e nunca aprova sozinho uma fase com aprovação.

O Koi não traz conector de chat nem de tickets. O agente steer usa as ferramentas que o próprio ambiente dele tem.

## Como começar

Prepare o projeto antes, como em qualquer execução headless: `yokai setup` uma vez, depois `yokai doctor`. Instale a skill auxiliar no agente que vai conduzir:

```bash
npx skills add getkoi/koi --skill yokai
```

Depois peça no chat, com um lugar para falar com você:

```text
/yokai steer as fases restantes. Me pergunte no Slack, em #pedidos, quando precisar de uma decisão.
```

O teto de gasto é opcional. Inclua `--max-cost 25` ou `--max-tokens` no pedido, e o agente passa a flag em toda execução. Sem isso, a execução não tem teto, e o agente não pergunta por um. O `yokai guidance steer` mostra as regras da skill no terminal, para um agente sem a skill.

## O que o agente faz

1. Confere o `yokai doctor` e se a árvore está limpa.
2. Inicia `yokai --json` em segundo plano, com a saída em um arquivo fora do repositório.
3. Espera o fim e lê a última linha da saída, o registro de resultado.
4. Numa parada, age conforme o código da parada, como na tabela abaixo.
5. Inicia a execução de novo, ou para e espera você.
6. Relata quais fases terminaram, o que corrigiu e quem decidiu o quê.

## O que ele pode fazer em cada parada

| Código da parada | O agente | Ele nunca |
| --- | --- | --- |
| `gated` | Pergunta a você. Inicia de novo com `--allow-gated` depois do seu sim para aquela fase | Aprova a fase sozinho, nem reaproveita um sim em outra fase |
| `recovery-exhausted`, `stall`, `contract-miss`, `not-converged` | Lê `.koi/run/FEEDBACK.md` e `.koi/run/saves/`, corrige a causa no código ou no plano, faz o commit e inicia de novo uma vez | Inicia de novo sem mudar nada |
| `budget` | Informa o que foi gasto e pergunta | Aumenta ou remove o seu teto |
| `login-required`, `refusal` | Avisa você | Inicia de novo antes da sua resposta |
| `turn-failed` | Inicia de novo uma vez, depois avisa você | Fica em ciclo |
| `gate-review-required`, `assessment-required`, `board-action` | Diz a você o que falta | Escreve a revisão, o tier ou a ação do quadro |
| `aborted` | Nada. Alguém parou a execução de propósito | Inicia de novo sem pedido |
| Um código que ele não conhece | Pergunta a você | Age |

Quatro regras valem em toda parada:

- **As verificações ficam como estão.** O agente não edita nada em `.koi/sensors/`, na revisão do gate, no status de um cartão nem nos limites do `.koi/yokai.yml`.
- **Uma correção por fase.** Depois da única correção e da nova execução, uma segunda parada na mesma fase vai para você.
- **Árvore limpa.** O agente faz o commit da correção antes de iniciar a execução de novo.
- **O fim do quadro é seu.** O agente relata e indica `/junji consolidate`.

## O que o Yokai garante e o que não garante

O agente steer é um chamador com um shell. O Yokai não o distingue de você, então a tabela vale pelo texto da skill, do mesmo modo que o Junji orienta um agente. O que o próprio Yokai garante não muda: os sensores, o contrato no disco e as fases com aprovação, que param a menos que a execução tenha `--allow-gated`.

Para manter uma decisão fora do alcance do agente, mantenha-a fora das ferramentas dele. Uma fase com aprovação só roda com `--allow-gated`. Um agente em que você não confia para usar essa flag não deve conduzir a execução.

## O registro de resultado

O `yokai --json` implica `--headless`. Cada linha do stdout é um objeto JSON, e a última é o resultado:

```json
{"type":"result","outcome":"halt","code":"recovery-exhausted","phase":"P3","reason":"recovery did not resolve P3 after 3 cycle(s)"}
```

Um script consegue ler o registro sem um agente:

```bash
yokai --json > run.jsonl
tail -n 1 run.jsonl | jq -r '.code // .outcome'
```

Os campos e todos os códigos de parada estão em [Comandos do Yokai](/docs/yokai/cli#registro-de-resultado).

## Quanto custa

Uma execução conduzida não tem teto de gasto, a menos que você defina um. Cada fase continua limitada: 3 iterações de Build, 3 ciclos de recuperação e uma correção do agente. Quando você passa `--max-cost` ou `--max-tokens`, o valor conta uma execução. Como o agente pode iniciar de novo uma vez por fase, o total pode passar dele. Os turnos do próprio agente são cobrados pelo ambiente dele, fora de qualquer teto. Peça ao agente o total de todas as execuções no relatório.

## O que pode dar errado

- **A execução sai com outro código e sem registro.** Ela não conseguiu começar: falta preparação ou o preflight falhou. Nenhuma fase rodou. Leia o fim do stderr.
- **A árvore está suja na execução seguinte.** O arquivo de saída está dentro do repositório, ou o agente deixou a correção sem commit. Tire o arquivo de lá e faça o commit da correção.
- **O agente inicia de novo depois de toda parada.** Ele não está seguindo a skill. Pare o agente e confira se a skill yokai está instalada para ele.

[Rodar sozinho](/docs/koi/autonomous) compara os jeitos de rodar. [Diagnóstico da execução](/docs/yokai/troubleshooting#códigos-de-parada) lista o que conferir em cada código de parada.
