# Deixar um agente cuidar das paradas

Peça ao seu agente de código para rodar o yokai por você com o /yokai steer. Ele inicia a execução, espera, corrige o que pode e pergunta quando a decisão é sua.

## Quando você precisa

Uma execução headless para quando precisa de uma pessoa, e ninguém é avisado. Com o `/yokai steer`, seu agente de código acompanha a execução no seu lugar. Ele inicia a execução e espera. Quando ela para, ele corrige o que pode e pergunta sobre o resto.

Esse agente é o **agente steer**. Ele fala com você pelas ferramentas que já tem, como chat, tickets ou e-mail. O Koi não acrescenta nenhuma.

O Yokai continua executando e conferindo cada fase. O agente steer só trabalha entre uma execução e a seguinte.

## Como começar

1. Prepare o projeto como em qualquer execução headless: `yokai setup` uma vez, depois `yokai doctor`.
2. Instale a skill auxiliar no agente que vai conduzir:

   ```bash
   npx skills add getkoi/koi --skill yokai
   ```

3. Peça no chat e diga onde falar com você:

   ```text
   /yokai steer as fases restantes. Me pergunte no Slack, em #pedidos, quando precisar de uma decisão.
   ```

Um agente sem a skill lê as mesmas regras com `yokai guidance steer`.

## O que acontece depois

O agente repete um ciclo até o quadro terminar ou até precisar de você:

1. Inicia `yokai --json` em segundo plano.
2. Espera a execução sair.
3. Lê por que ela parou: o código de parada, na última linha da saída.
4. Corrige a causa e inicia de novo, ou manda uma mensagem e espera.

No fim, ele relata quais fases terminaram, o que corrigiu e o que você decidiu.

Uma mensagem do agente é parecida com esta:

```text
O Yokai parou na P3 com o código gated: a fase precisa de aprovação. Responda sim e eu rodo a P3.
```

## O que o agente faz em cada parada

Toda parada traz um código de parada. O agente escolhe a ação por esse código.

| A execução parou porque | Código de parada | O agente |
| --- | --- | --- |
| A próxima fase precisa da sua aprovação | `gated` | Pergunta a você. Depois do seu sim, inicia de novo com `--allow-gated` |
| Uma fase não passou nas verificações ou não avançou | `recovery-exhausted`, `stall`, `contract-miss`, `not-converged` | Lê os apontamentos, corrige a causa, faz o commit e inicia de novo. Uma vez por fase |
| Um turno do agente falhou ou estourou o tempo | `turn-failed` | Inicia de novo uma vez. Na segunda falha seguida, avisa você |
| O teto de gasto foi atingido | `budget` | Informa o que foi gasto e espera |
| O agente de código pediu login ou recusou a tarefa | `login-required`, `refusal` | Avisa você e espera |
| Falta uma ação sua: uma revisão, um tier ou um verbo do Junji | `gate-review-required`, `assessment-required`, `board-action` | Diz o que falta e espera |
| Alguém parou a execução | `aborted` | Deixa a execução parada |
| Outro motivo | Um código que ele não conhece | Pergunta a você |

[Diagnóstico da execução](/docs/yokai/troubleshooting#códigos-de-parada) diz o que conferir em cada código quando o agente perguntar.

## O que continua com você

Quatro coisas continuam com você. O agente pergunta sobre elas e nunca decide:

- **As verificações.** O agente não edita `.koi/sensors/`, a revisão do gate, o status de um cartão nem os limites do `.koi/yokai.yml`.
- **A aprovação.** Um sim vale para uma fase. Na próxima fase com aprovação, o agente pergunta de novo.
- **O teto.** O agente passa o número que você deu e nunca muda esse número.
- **O fim do quadro.** O agente relata e indica `/junji consolidate`. Encerrar a execução é com você.

## Definir um teto de gasto (opcional)

Uma execução conduzida não tem teto de gasto, a menos que você defina um. Para definir, inclua a flag no pedido:

```text
/yokai steer as fases restantes com --max-cost 25. Me pergunte no Slack, em #pedidos.
```

Use `--max-tokens` com agentes que não informam custo.

- O teto conta cada execução a partir do zero. Como o agente inicia várias, o total pode passar do número. O relatório dele traz a soma.
- Os turnos do próprio agente steer são cobrados pelo ambiente dele, fora do teto.
- Sem teto, cada fase continua limitada: 3 iterações de Build, 3 ciclos de recuperação e uma correção do agente.

## Até onde confiar

O Yokai não distingue o agente steer de você. Os dois são um chamador com um shell. Por isso, as regras acima valem pelo texto da skill, e o Yokai não as impõe.

O que o próprio Yokai garante não muda:

- Os sensores conferem cada fase.
- O contrato é conferido no disco.
- Uma fase com aprovação para, a menos que a execução tenha `--allow-gated`.

Para manter uma decisão longe do agente, deixe-a fora das ferramentas dele. Um agente em que você não confia para usar `--allow-gated` não deve conduzir a execução.

## Sem agente: ler o resultado

O `yokai --json` é uma execução headless que escreve JSON no stdout, um objeto por linha. A última linha é o registro de resultado:

```json
{"type":"result","outcome":"halt","code":"recovery-exhausted","phase":"P3","reason":"recovery did not resolve P3 after 3 cycle(s)"}
```

Um script consegue ler o registro:

```bash
yokai --json > run.jsonl
tail -n 1 run.jsonl | jq -r '.code // .outcome'
```

[Comandos do Yokai](/docs/yokai/cli#registro-de-resultado) lista os campos e todos os códigos de parada.

## O que pode dar errado

| Sintoma | Causa | Correção |
| --- | --- | --- |
| A saída não tem registro de resultado | A execução não conseguiu começar, então nenhuma fase rodou. Falta preparação ou o preflight falhou | Leia o fim do stderr e rode `yokai doctor` |
| A árvore está suja na execução seguinte | O arquivo de saída está dentro do repositório, ou o agente deixou a correção sem commit | Tire o arquivo de lá e faça o commit da correção |
| O agente inicia de novo depois de toda parada | Ele não está seguindo a skill | Pare o agente e confira se a skill yokai está instalada para ele |

[Rodar sozinho](/docs/koi/autonomous) compara os jeitos de rodar.
