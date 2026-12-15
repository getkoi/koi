# Conduzir com um agente

Peça ao seu agente de código para rodar o yokai por você com /yokai steer. Ele inicia a execução, espera, corrige o que pode e pergunta quando a decisão é sua.

Uma execução headless para quando precisa de uma pessoa, e ninguém é avisado. Com o `/yokai steer`, o seu agente de código acompanha a execução no seu lugar: ele inicia a execução, espera, corrige o que pode quando ela para e pergunta a você sobre o resto.

Esse agente é o **agente steer**. Ele fala com você pelas ferramentas que já tem, como chat, tickets ou e-mail, e o Koi não acrescenta nenhuma. O Yokai continua executando e conferindo cada fase. O agente steer só trabalha entre uma execução e a seguinte.

<figure class="diagram" aria-labelledby="dg-steer-caption">
<figcaption id="dg-steer-caption">O ciclo do agente steer</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-steer-caption">
<svg viewBox="0 0 560 144" width="560" height="144" role="img" aria-labelledby="dg-steer-title dg-steer-desc">
<title id="dg-steer-title">O que o agente steer faz quando uma execução para</title>
<desc id="dg-steer-desc">O agente steer inicia o yokai com a flag json. Quando a execução sai, o agente lê o código de parada. Se consegue corrigir a causa, ele corrige e inicia a execução de novo. Se a decisão é sua, ele pergunta a você.</desc>
<defs><marker id="dg-steer-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="48">yokai --json</text>
<path class="dg-line" d="M164 48H196" marker-end="url(#dg-steer-head)"/>
<text class="dg-note" x="180" y="8">a execução sai</text>
<rect class="dg-box is-solid" x="200" y="24" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="48">Código de parada</text>
<path class="dg-line" d="M364 48H396" marker-end="url(#dg-steer-head)"/>
<text class="dg-note" x="380" y="8">decisão sua</text>
<rect class="dg-box" x="400" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="48">Pergunta a você</text>
<path class="dg-line" d="M280 76V112H80V80" marker-end="url(#dg-steer-head)"/>
<text class="dg-note" x="180" y="128">corrige a causa e inicia de novo</text>
</svg>
</div>
</figure>

## Como começar

1. Prepare o projeto como em qualquer execução headless: `yokai setup` uma vez, depois `yokai doctor`. Ou peça `/yokai setup` ao agente, que faz as mesmas escolhas no chat.
2. Instale a skill auxiliar no agente que vai conduzir:

   ```bash
   npx skills add getkoi/koi --skill yokai
   ```

3. Peça no chat e diga onde falar com você:

   ```text
   /yokai steer as fases restantes. Me pergunte no Slack, em #pedidos, quando precisar de uma decisão.
   ```

Um agente sem a skill lê as mesmas regras com `yokai guidance steer`.

## O ciclo

O agente repete quatro passos até o quadro terminar ou até precisar de você:

1. Inicia o `yokai --json` em segundo plano.
2. Espera a execução sair.
3. Lê o código de parada na última linha da saída.
4. Corrige a causa e inicia de novo, ou envia uma mensagem a você e espera.

Uma mensagem do agente é mais ou menos assim:

```text
O Yokai parou na P3 com o código gated: a fase precisa de aprovação. Responda sim e eu rodo a P3.
```

No fim, ele relata quais fases terminaram, o que corrigiu e o que você decidiu.

## O que o agente faz em cada parada

O agente escolhe a ação pelo código de parada.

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

Quando o agente perguntar, [Problemas na execução](/docs/yokai/troubleshooting#códigos-de-parada) diz o que conferir em cada código.

## O que continua com você

O agente pergunta sobre quatro coisas e nunca decide nenhuma delas.

| É seu | O que o agente faz no lugar |
| --- | --- |
| As verificações | Ele não edita `.koi/sensors/`, a revisão do gate, o status de um cartão nem os limites do `.koi/yokai.yml` |
| A aprovação | Um sim vale para uma fase. Na próxima fase com aprovação, ele pergunta de novo |
| O teto | Ele passa o número que você deu e nunca o altera |
| O fim do quadro | Ele relata e aponta o `/junji consolidate`. Encerrar o trabalho é com você |

## Definir um teto de gasto

Uma execução conduzida não tem teto de gasto, a menos que você defina um. Inclua a flag no pedido:

```text
/yokai steer as fases restantes com --max-cost 25. Me pergunte no Slack, em #pedidos.
```

Use `--max-tokens` com agentes que não informam custo.

- **O total pode passar do número.** O teto conta cada execução a partir do zero, e o agente inicia várias. O relatório dele traz a soma.
- **Os turnos do próprio agente steer ficam fora do teto.** Quem cobra por eles é o ambiente dele.
- **Cada fase é limitada mesmo sem teto:** 3 iterações de Build, 3 ciclos de recuperação e uma correção do agente.

## Até onde confiar

O Yokai não distingue o agente steer de você, porque os dois são um chamador com um shell. Por isso as regras acima valem pelo texto da skill, e o Yokai não as impõe.

O que o próprio Yokai garante não muda: os sensores conferem cada fase, o contrato é conferido no disco, e uma fase com aprovação para se a execução não tiver `--allow-gated`.

Para manter uma decisão longe do agente, deixe-a fora das ferramentas dele. Um agente em que você não confia para usar `--allow-gated` não deve conduzir a execução.

## Sem agente

O `yokai --json` escreve um objeto JSON por linha, e a última linha é o registro de resultado. Um script consegue ler:

```bash
yokai --json > run.jsonl
tail -n 1 run.jsonl | jq -r '.code // .outcome'
```

[Comandos do Yokai](/docs/yokai/cli#registro-de-resultado) lista os campos e todos os códigos de parada.

## O que pode dar errado

| Sintoma | Causa | Correção |
| --- | --- | --- |
| A saída não tem registro de resultado | A execução não conseguiu começar, então nenhuma fase rodou. Falta preparação ou a verificação inicial falhou | Leia o fim do stderr e rode `yokai doctor` |
| A árvore está suja na execução seguinte | O arquivo de saída está dentro do repositório, ou o agente deixou a correção sem commit | Tire o arquivo de lá e faça o commit da correção |
| O agente inicia de novo depois de toda parada | Ele não está seguindo a skill | Pare o agente e confira se a skill yokai está instalada para ele |
