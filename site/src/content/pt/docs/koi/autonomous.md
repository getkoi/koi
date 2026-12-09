# Execução autônoma

Deixe as fases rodando sem ficar olhando: o /junji goal no chat do seu agente, ou o yokai --headless em um terminal, servidor ou CI. O Koi para e mostra o motivo quando precisa de você.

Com o plano combinado e as fases no quadro, há dois jeitos de executá-las sem você. Os dois leem o mesmo `.koi/run/`, verificam cada fase antes de começar a próxima e param quando precisam de uma pessoa.

<figure class="diagram" aria-labelledby="dg-ways-caption">
<figcaption id="dg-ways-caption">Dois jeitos, o mesmo quadro</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-ways-caption">
<svg viewBox="0 0 560 192" width="560" height="192" role="img" aria-labelledby="dg-ways-title dg-ways-desc">
<title id="dg-ways-title">O goal e o Yokai leem o mesmo quadro e avisam você</title>
<desc id="dg-ways-desc">O /junji goal e o yokai --headless leem e gravam a mesma pasta .koi/run/. Quando param, o goal avisa você com um relatório no chat, e o Yokai, com o código de saída.</desc>
<defs><marker id="dg-ways-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box is-solid" x="0" y="72" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="80" y="96">.koi/run/</text>
<path class="dg-line" d="M80 68V48H196" marker-start="url(#dg-ways-head)" marker-end="url(#dg-ways-head)"/>
<text class="dg-note" x="138" y="32">lê e grava</text>
<path class="dg-line" d="M80 124V144H196" marker-start="url(#dg-ways-head)" marker-end="url(#dg-ways-head)"/>
<text class="dg-note" x="138" y="160">lê e grava</text>
<rect class="dg-box" x="200" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="48">/junji goal</text>
<rect class="dg-box" x="200" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="144">yokai --headless</text>
<path class="dg-line" d="M364 48H480V68" marker-end="url(#dg-ways-head)"/>
<text class="dg-note" x="430" y="32">relatório no chat</text>
<path class="dg-line" d="M364 144H480V124" marker-end="url(#dg-ways-head)"/>
<text class="dg-note" x="430" y="160">código de saída</text>
<rect class="dg-box" x="400" y="72" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="96">Você</text>
</svg>
</div>
</figure>

## Qual escolher

Use o `goal` quando você já está no chat e quer o caminho mais leve. Use o Yokai quando a execução é longa, não pode depender do chat aberto ou precisa de juiz, recuperação e teto de custo.

| | `/junji goal` | `yokai --headless` |
| --- | --- | --- |
| Onde roda | No chat do seu agente | Em um terminal, servidor ou CI |
| Cada fase | Um subagente novo | Plan, Build e Seal, em sessões novas do agente |
| Quem verifica | O subagente roda a barra de verificação | O Yokai roda os sensores revisados, e um juiz só de leitura revisa a mudança |
| Se algo falha | Para. Nunca tenta de novo | A recuperação corrige ou diagnostica a falha e tenta de novo |
| Limites | Nenhum | `--max-cost`, `--max-tokens`, `--max-iters` |
| Precisa de | Junji e um agente com objetivos longos e subagentes | `yokai setup` uma vez, conferido com `yokai doctor` |
| Como avisa | Um relatório no chat | Código de saída `0` ou `2`, e o motivo no stderr |

Nenhum dos dois roda `/junji iterate` ou `/junji consolidate`. Com o quadro vazio, os dois indicam `/junji consolidate` e param, porque encerrar a execução é sempre com você.

## No chat: /junji goal

```text
/junji goal --until P3
```

O agente executa as fases prontas, uma por vez. Para cada fase, ele abre um subagente novo, espera o relatório e lê o quadro de novo.

<figure class="diagram" aria-labelledby="dg-goal-caption">
<figcaption id="dg-goal-caption">Uma fase por vez, cada uma em um subagente novo</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-goal-caption">
<svg viewBox="0 0 560 216" width="560" height="216" role="img" aria-labelledby="dg-goal-title dg-goal-desc">
<title id="dg-goal-title">O ciclo do goal e as saídas dele</title>
<desc id="dg-goal-desc">O goal lê o quadro. Com uma fase pronta, abre um subagente novo com /junji next --subagent, e o subagente roda as verificações. Com as verificações verdes, o goal lê o quadro de novo. Com uma verificação vermelha ou uma falha do subagente, ele para e chama você. Ele também para em uma fase com aprovação, depois da fase de --until ou no fim do quadro.</desc>
<defs><marker id="dg-goal-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="48">Lê o quadro</text>
<path class="dg-line" d="M164 48H196" marker-end="url(#dg-goal-head)"/>
<text class="dg-note" x="180" y="8">fase pronta</text>
<rect class="dg-box" x="200" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="48">Subagente novo</text>
<text class="dg-note" x="280" y="88">/junji next --subagent</text>
<path class="dg-line" d="M364 48H396" marker-end="url(#dg-goal-head)"/>
<rect class="dg-box" x="400" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="48">Verificações</text>
<path class="dg-line" d="M440 76V104H80V76" marker-end="url(#dg-goal-head)"/>
<text class="dg-note" x="260" y="120">verde: lê de novo</text>
<path class="dg-line" d="M520 76V148" marker-end="url(#dg-goal-head)"/>
<text class="dg-note is-end" x="504" y="128">vermelho ou falha</text>
<path class="dg-line" d="M40 76V176H396" marker-end="url(#dg-goal-head)"/>
<text class="dg-note is-start" x="56" y="160">aprovação, --until ou fim do quadro</text>
<rect class="dg-box is-solid" x="400" y="152" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="480" y="176">Para e chama você</text>
</svg>
</div>
</figure>

O goal para:

- depois da fase indicada em `--until`, incluída;
- em uma verificação vermelha, em uma fase com aprovação ou quando um subagente falha;
- quando não sobra fase pronta. Aí ele indica `/junji consolidate`.

Ele nunca tenta uma fase de novo, e o agente precisa ficar aberto enquanto o goal roda. Se o agente não tem ferramenta de objetivo longo ou de subagente, o `goal` avisa e não muda nada.

| Opção | Efeito |
| --- | --- |
| `--until P3` | Para depois da fase P3, incluída |
| `--allow-gated` | Autoriza todas as fases com aprovação neste goal. As diretrizes permanentes de `CONTEXT.md` continuam valendo |
| `--review` | Executa as fases, revisa a branch com `/junji review`, executa as correções e revisa de novo. Para na aprovação, em uma parada ou depois de três rodadas |

A [referência do goal](/docs/junji/goal) tem os detalhes.

## No terminal, servidor ou CI: yokai --headless

Prepare o projeto uma vez, em um terminal interativo, com `yokai setup`, porque o modo headless nunca abre o setup e nunca grava padrões. O setup deixa prontos os sensores revisados e as configurações. Quando os tiers usam modelos diferentes, ele também registra um tier e um motivo para cada fase não concluída.

Depois confira e rode na máquina da execução:

```bash
yokai doctor
yokai --headless --max-cost 25
```

Cada fase passa por Plan, Build e Seal. No Build, um turno de código altera o projeto, o Yokai roda os sensores e um juiz só de leitura revisa a mudança. O Seal registra o resultado e faz um commit.

<figure class="diagram" aria-labelledby="dg-phase-caption">
<figcaption id="dg-phase-caption">O Yokai confere cada fase no disco</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-phase-caption">
<svg viewBox="0 0 560 312" width="560" height="312" role="img" aria-labelledby="dg-phase-title dg-phase-desc">
<title id="dg-phase-title">Uma fase no Yokai, da execução à conferência</title>
<desc id="dg-phase-desc">Uma fase passa por Plan, por Build (código, sensores e juiz) e por Seal, que faz um commit. Depois o Yokai confere o resultado no disco. Com tudo certo, a próxima fase começa. Se faltou algo, ou se o Build não fechou, a recuperação age e o Yokai confere de novo. Depois de três ciclos de recuperação, a execução para com o código de saída 2.</desc>
<defs><marker id="dg-phase-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="48">Plan</text>
<path class="dg-line" d="M164 48H196" marker-end="url(#dg-phase-head)"/>
<rect class="dg-box" x="200" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="48">Build</text>
<text class="dg-note" x="280" y="8">código, sensores, juiz</text>
<path class="dg-line" d="M364 48H396" marker-end="url(#dg-phase-head)"/>
<rect class="dg-box" x="400" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="48">Seal</text>
<text class="dg-note" x="480" y="8">um commit</text>
<path class="dg-line" d="M480 76V132" marker-end="url(#dg-phase-head)"/>
<path class="dg-line" d="M280 76V132" marker-end="url(#dg-phase-head)"/>
<text class="dg-note is-end" x="264" y="104">Build não fechou</text>
<rect class="dg-box" x="200" y="136" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="160">Recuperação</text>
<rect class="dg-box is-solid" x="400" y="136" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="480" y="160">Confere no disco</text>
<path class="dg-line" d="M396 152H364" marker-end="url(#dg-phase-head)"/>
<text class="dg-note" x="380" y="120">faltou algo</text>
<path class="dg-line is-dashed" d="M364 168H396" marker-end="url(#dg-phase-head)"/>
<text class="dg-note" x="380" y="200">confere de novo</text>
<path class="dg-line" d="M280 188V244" marker-end="url(#dg-phase-head)"/>
<text class="dg-note is-end" x="264" y="224">depois de 3 ciclos</text>
<path class="dg-line" d="M480 188V244" marker-end="url(#dg-phase-head)"/>
<text class="dg-note is-end" x="464" y="224">tudo certo</text>
<rect class="dg-box" x="200" y="248" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="272">Parada · código 2</text>
<rect class="dg-box" x="400" y="248" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="272">Próxima fase</text>
</svg>
</div>
</figure>

Só os sensores dão uma fase como pronta. O juiz pode mandar o código para mais uma iteração de Build, mas nunca aprova a fase.

Depois do Seal, o Yokai confere no disco: o cartão está `done`, existe um commit novo, o gate está verde e a árvore está limpa. Se algo faltar, a recuperação corrige o registro ou diagnostica a falha, e o Yokai confere de novo. Ele segue assim, de fase em fase, até uma parada ou o fim do quadro.

Nem sempre você precisa de `--headless`. Toda execução em que a entrada ou a saída padrão não é um terminal já roda headless: um job de CI, um pipe, o `nohup`.

### Limites

| Flag | Efeito |
| --- | --- |
| `--once` | Executa uma fase e sai |
| `--max-cost <usd>` | Para antes de um turno quando a execução já gastou esse valor. Um turno em andamento pode passar do limite |
| `--max-tokens <n>` | O mesmo em tokens, para agentes que não informam custo |
| `--max-iters <n>` | Iterações de Build por fase |
| `--allow-gated` | Autoriza as fases com aprovação nesta execução. As diretrizes permanentes continuam valendo |

Por padrão, cada Build para depois de 3 iterações, e a recuperação, depois de 3 ciclos em uma fase (`recovery_cycles`). Esses limites valem por fase. Numa execução sem ninguém olhando, defina também `--max-cost` ou `--max-tokens`, para a execução inteira ter um freio.

### Códigos de saída

| Código | O que aconteceu |
| --- | --- |
| `0` | Não sobrou fase pronta, ou o `--once` avançou uma fase |
| `2` | Uma parada. O motivo está no stderr, depois de `⚠ halt —`. Com `--json`, a última linha do stdout traz também um [código de parada](/docs/yokai/cli#registro-de-resultado) que um script consegue ler |
| `141` | Quem lia a saída padrão fechou o pipe, por exemplo `\| head`. O Yokai encerra o agente e sai sem mensagem, e a próxima execução retoma a fase |
| Outro | O Yokai não conseguiu começar, por exemplo porque falta preparação ou o preflight falhou. Nenhuma fase rodou |

Para manter uma execução rodando sem leitor, escreva num arquivo, como na receita com `nohup` abaixo. Mais flags em [Rodar as fases](/docs/yokai/run) e em [Cockpit e modo headless](/docs/architecture/interfaces).

## Com um agente nas paradas: /yokai steer

Uma execução headless para e espera você, mas o seu agente de código pode esperar no seu lugar:

```text
/yokai steer as fases restantes. Me pergunte no Slack quando precisar de uma decisão.
```

O agente inicia a execução e lê o código de parada toda vez que ela para:

| Parada | O que o agente faz |
| --- | --- |
| Fase com aprovação | Pede o seu sim |
| Fase que não passou | Corrige a causa e inicia de novo, uma vez por fase |
| Qualquer outra | Avisa você e espera |

O Yokai continua executando e conferindo cada fase. O agente nunca edita as verificações e nunca aprova uma fase.

[Conduzir com um agente](/docs/yokai/steer) traz a tabela completa e os limites.

## Receitas

### Deixar rodando durante a noite

No `tmux`, você mantém o cockpit e pode olhar quando quiser:

```bash
tmux new -s koi 'yokai --max-cost 25'
```

Saia com `Ctrl-b d` e volte com `tmux attach -t koi`. Numa parada, o cockpit fica aberto com `HALT` e o motivo.

Sem `tmux`, rode em segundo plano e guarde um log:

```bash
nohup yokai --headless --max-cost 25 > yokai.log 2>&1 &
```

### Receber um alerta numa parada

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

Os dois pegam qualquer saída diferente de zero, porque tanto uma parada (`2`) quanto uma falha ao começar precisam de você.

Para saber por que parou, rode com `--json` e leia o código de parada na última linha:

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

O job falha numa parada, então a execução com erro é o seu sinal, e o log mostra o motivo. Os commits das fases que passaram são enviados de qualquer jeito.

## Onde você entra

| Quando | O que fazer |
| --- | --- |
| Uma fase com aprovação | Leia a fase e autorize: `yokai --allow-gated`, `/junji goal --allow-gated` ou aprovando no chat com `/junji next`. Preparar o Yokai ou importar um plano nunca conta como aprovação |
| Uma parada | Leia o motivo, corrija a causa e rode de novo. A execução continua a partir do status do cartão. Veja [Consertar uma execução](/docs/koi/resume). Um [agente steer](/docs/yokai/steer) faz isso em algumas paradas e pergunta a você nas outras |
| Um juiz que continua dizendo não | Os apontamentos dele vão para `.koi/run/FEEDBACK.md` e geram mais uma iteração de Build. Você só os vê se a execução parar, por exemplo no teto de custo |
| O fim do quadro | Teste a mudança. Acrescente trabalho com `/junji iterate` ou encerre com `/junji consolidate`, que sempre precisa de uma pessoa |

## Próximas cartas

- [![](/art/verbs/goal-card.webp) goal · Encadear fases](/docs/junji/goal)
- [![](/art/verbs/yokai-card.webp) Yokai · Executar fases preparadas](/docs/yokai)
