# Rodar sozinho

Deixe as fases rodando. O /junji goal as executa no chat do seu agente; o yokai --headless, em um terminal, em um servidor ou no CI. Nos dois casos, o Koi para e mostra o motivo quando precisa de você.

Com o plano combinado e as fases no quadro, você não precisa ficar olhando. Há dois jeitos de executar as fases sozinhas. Os dois leem o mesmo `.koi/run/`, verificam cada fase antes de começar a próxima e param do mesmo modo: quando precisam de uma pessoa, param e mostram o motivo.

## Dois jeitos de rodar

| | `/junji goal` | `yokai --headless` |
| --- | --- | --- |
| Onde roda | No chat do seu agente | Em um terminal, em um servidor ou no CI |
| Cada fase | Um subagente novo roda `/junji next --subagent` | Plan, Build e Seal, cada um em sessões novas do agente |
| Verificações | O subagente roda a barra de verificação | O Yokai roda ele mesmo os sensores revisados, e um juiz só de leitura revisa a mudança |
| Quando algo falha | Para. Nunca tenta de novo | A recuperação corrige ou diagnostica a falha e tenta de novo (ligada por padrão) |
| Orçamento | Nenhum | `--max-cost`, `--max-tokens`, `--max-iters` |
| Precisa de | Junji e um agente com objetivos longos e subagentes | Um projeto todo preparado: `yokai setup` uma vez, conferido com `yokai doctor` |
| Como avisa | Um relatório no chat | Código de saída `0` ou `2`, e o motivo no stderr |

Nenhum dos dois roda `/junji iterate` ou `/junji consolidate`. Quando o quadro esvazia, os dois indicam `/junji consolidate` e param. Encerrar a execução é sempre com você.

Escolha o `goal` quando já está no chat e quer o caminho mais leve. Escolha o Yokai quando a execução é longa, quando ela não pode depender do chat aberto ou quando você quer juiz, recuperação e teto de custo.

## No chat do agente: /junji goal

```text
/junji goal --until P3
```

O Junji pede ao seu agente a ferramenta de objetivo longo e passa um único objetivo: executar as fases prontas, uma por vez. Para cada fase, o agente abre um subagente novo com `/junji next --subagent`, espera o relatório e lê o quadro de novo. O goal para:

- depois da fase indicada em `--until`, incluída;
- em uma verificação vermelha, em uma fase com aprovação ou quando um subagente falha;
- quando não sobra nenhuma fase pronta. Aí ele indica `/junji consolidate`.

Ele nunca tenta uma fase de novo. Se o seu agente não tem ferramenta de objetivo ou de subagente, o `goal` avisa e não muda nada. O agente precisa ficar aberto enquanto o goal roda.

Mais duas opções:

- `--allow-gated` autoriza todas as fases com aprovação neste goal, respeitando as diretrizes permanentes de `CONTEXT.md`.
- `--review` acrescenta uma rodada de revisão: executa as fases, revisa a branch com `/junji review`, executa as fases de correção que ela criar e revisa de novo. Para na aprovação, em uma parada ou depois de três rodadas.

A [referência do goal](/docs/junji/goal) tem os detalhes.

## Em um terminal, servidor ou CI: yokai --headless

O modo headless nunca abre o setup e nunca grava padrões. Prepare o projeto uma vez em um terminal interativo com `yokai setup`: sensores revisados, as configurações salvas e, quando os tiers usam modelos diferentes, um tier e um motivo para cada fase não concluída. Depois confira na máquina que vai rodar:

```bash
yokai doctor
yokai --headless --max-cost 25
```

Cada fase passa por Plan, por um ciclo de Build e por Seal. No Build, um turno de código altera o projeto, o Yokai roda os sensores e um juiz só de leitura revisa a mudança. O juiz pode mandar o código para mais uma iteração, mas nunca dá a fase como pronta. Isso só os sensores fazem. O Seal registra o resultado e faz um commit. Depois o Yokai confere no disco: o cartão está `done`, existe um commit novo, o gate está verde e a árvore está limpa. Se algo faltar, a recuperação corrige o registro ou diagnostica a falha e tenta de novo. O Yokai segue de fase em fase até uma parada ou o fim do quadro.

Nem sempre você precisa de `--headless`. Toda execução em que a entrada ou a saída padrão não é um terminal já roda headless: um job de CI, um pipe, o `nohup`.

| Flag | Efeito |
| --- | --- |
| `--once` | Executa uma fase e sai |
| `--max-cost <usd>` | Para antes de um turno quando a execução já gastou esse valor. Um turno em andamento pode passar do limite |
| `--max-tokens <n>` | O mesmo em tokens, para agentes que não informam custo |
| `--max-iters <n>` | Iterações de Build por fase |
| `--allow-gated` | Autoriza as fases com aprovação nesta execução. As diretrizes permanentes continuam valendo |

A recuperação para depois de 3 ciclos em uma fase (`recovery_cycles`), e cada Build depois de 3 iterações. Numa execução sem ninguém olhando, defina também `--max-cost` ou `--max-tokens` para a execução inteira ter um freio.

Quando termina, o código de saída diz como:

- `0`: não sobrou fase pronta, ou o `--once` avançou uma fase.
- `2`: uma parada. O motivo está no stderr, depois de `⚠ halt —`. Com `--json`, a última linha do stdout traz também um [código de parada](/docs/yokai/cli#registro-de-resultado) que um script consegue ler.
- `141`: quem lia a saída padrão fechou o pipe, por exemplo `| head`. O Yokai interrompe a execução, encerra o agente e sai sem mensagem. A próxima execução retoma a fase. Para manter uma execução rodando sem leitor, escreva num arquivo, como na receita com `nohup` abaixo.
- Outro código diferente de zero: o Yokai não conseguiu começar, por exemplo porque falta preparação ou o preflight falhou. Nenhuma fase rodou.

Mais flags em [Executar fases](/docs/yokai/run) e em [Cockpit e modo headless](/docs/architecture/interfaces).

## Com um agente nas paradas: /yokai steer

Uma execução headless para e espera você. Seu agente de código pode ficar nesse lugar: ele inicia a execução, espera e age a cada parada com as ferramentas que já tem, como chat ou tickets.

```text
/yokai steer as fases restantes com --max-cost 25. Me pergunte no Slack quando precisar de uma decisão.
```

O agente lê o código da parada e segue uma tabela fixa. Ele pergunta a você antes de uma fase com aprovação, corrige a causa de uma falha uma vez por fase e inicia de novo, e informa quando o orçamento acaba. Ele nunca edita as verificações e nunca aprova uma fase sozinho. O Yokai continua executando e conferindo cada fase.

[Deixar um agente cuidar das paradas](/docs/yokai/steer) traz a tabela e os limites.

## Receitas

### Deixar rodando durante a noite

No `tmux`, você mantém o cockpit e pode dar uma olhada quando quiser:

```bash
tmux new -s koi 'yokai --max-cost 25'
```

Saia com `Ctrl-b d` e entre de novo com `tmux attach -t koi`. Numa parada, o cockpit fica aberto com `HALT` e o motivo.

Sem `tmux`, rode em segundo plano e guarde um log:

```bash
nohup yokai --headless --max-cost 25 > yokai.log 2>&1 &
```

### Receber um alerta seu numa parada

O Koi não manda notificações. O código de saída é o sinal, e você pode ligá-lo ao que já usa. No macOS:

```bash
yokai --headless --max-cost 25 \
  || osascript -e 'display notification "O yokai parou. Veja o motivo." with title "koi"'
```

Ou mande para um webhook seu:

```bash
yokai --headless --max-cost 25 > yokai.log 2>&1
status=$?
if [ "$status" -ne 0 ]; then
  curl -fsS -X POST -H 'Content-Type: application/json' \
    -d "{\"text\":\"yokai saiu com $status\"}" "$MEU_WEBHOOK_URL"
fi
```

Os dois pegam qualquer saída diferente de zero. Tanto uma parada (`2`) quanto uma falha ao começar precisam de você.

Para dizer por que parou, rode com `--json` e leia o código na última linha:

```bash
yokai --json --max-cost 25 > run.jsonl
tail -n 1 run.jsonl | jq -r '.code // .outcome'
```

### Rodar no CI

Um esboço para o GitHub Actions. A branch da execução precisa ter um `.koi/` preparado, já no commit. Adapte a instalação e o login ao seu agente.

```yaml
name: koi
on: workflow_dispatch
jobs:
  phases:
    runs-on: ubuntu-latest
    timeout-minutes: 360
    permissions:
      contents: write
    steps:
      - uses: actions/checkout@v4
        with:
          ref: koi/orders-export
      - name: Instalar koi, yokai e o seu agente
        run: |
          # o instalador do koi da página Instalar, depois:
          koi setup --yes
          # instale o seu agente e faça login aqui
      - name: Identidade Git para os commits das fases
        run: |
          git config user.name "koi"
          git config user.email "koi@users.noreply.github.com"
      - name: Executar as fases
        run: yokai --headless --max-cost 25
      - name: Enviar o que passou
        if: always()
        run: git push
```

O job falha numa parada, então a execução com erro é o seu sinal. O log mostra o motivo. Os commits das fases que passaram são enviados de qualquer jeito.

## Onde você entra

- **Uma fase com aprovação.** Você a marcou como dependente da sua aprovação. Leia a fase e autorize: `yokai --allow-gated`, `/junji goal --allow-gated` ou aprovando no chat com `/junji next`. Preparar o Yokai ou importar um plano nunca conta como aprovação.
- **Uma parada.** Leia o motivo, corrija a causa e rode de novo. A execução continua a partir do status do cartão. Veja [Quando a execução para](/docs/koi/resume). Um [agente steer](/docs/yokai/steer) faz isso em algumas paradas e pergunta a você nas outras.
- **Um juiz que continua dizendo não.** Os apontamentos dele vão para `.koi/run/FEEDBACK.md` e geram mais uma iteração de Build. Você só os vê se a execução parar, por exemplo no teto de custo.
- **O fim do quadro.** Teste a mudança você mesmo. Acrescente trabalho com `/junji iterate` ou encerre com `/junji consolidate`. Consolidar sempre precisa de uma pessoa.

## Próximas cartas

- [![](/art/verbs/goal-card.webp) goal · Encadear fases](/docs/junji/goal)
- [![](/art/verbs/yokai-card.webp) Yokai · Executar fases preparadas](/docs/yokai)
