# Tiers de modelo

O Yokai não fixa um modelo para a execução inteira. Cada fase recebe um tier de capacidade, cada tier lista candidatos de agente e modelo em ordem, e cada turno usa o primeiro candidato que abrir.

Renomear um campo e redesenhar uma máquina de estados não pedem o mesmo modelo. Um tier diz quanta capacidade uma fase precisa, e as suas configurações ligam cada tier a agentes e modelos concretos. Quando um provedor muda os modelos, você edita uma lista no `.koi/yokai.yml`, e não cada fase.

O Junji sozinho não usa tiers. Com `/junji next`, a fase roda com o agente e o modelo que estiverem abertos.

## As peças

| Peça | O que é |
| --- | --- |
| Tier | Uma de quatro faixas: `low`, `medium`, `high` ou `ultra`. O padrão é `medium` |
| Avaliação de fase | O tier escolhido para uma fase, com um motivo de uma linha, aprovado por uma pessoa. Em um quadro JSON, fica no cartão como `"yokai": {"model-tier": "high", "reason": "..."}` |
| Candidato | Um agente com modelo, esforço e velocidade opcionais, como `{agent: claude, model: opus}`. Um tier guarda uma lista ordenada de candidatos, e o primeiro é o preferido |
| Papel | O tipo de turno. Plan, coder, judge e seal usam o tier da fase, a menos que você os suba. Repair, fix e triage (Diagnose) usam `ultra`, a menos que você mude |

Um tier é uma faixa, não um modelo. O Yokai trata os IDs de modelo como textos opacos que o agente fornece.

## Como um turno escolhe o candidato

<figure class="diagram" aria-labelledby="dg-tiers-caption">
<figcaption id="dg-tiers-caption">Do tier da fase ao agente que responde</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-tiers-caption">
<svg viewBox="0 0 560 272" width="560" height="272" role="img" aria-labelledby="dg-tiers-title dg-tiers-desc">
<title id="dg-tiers-title">Como o tier é resolvido e os candidatos são tentados</title>
<desc id="dg-tiers-desc">O tier da fase, no cartão do quadro, escolhe uma faixa. Um ajuste por papel no yokai.yml pode elevar a faixa para um tipo de turno. A faixa lista candidatos em ordem. O turno abre com o primeiro candidato; se ele estiver inacessível, limitado ou instável, o Yokai registra um skip e tenta o segundo.</desc>
<defs><marker id="dg-tiers-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="184" y="24" width="176" height="48" rx="4"/>
<text class="dg-label" x="272" y="48">Ajuste por papel</text>
<path class="dg-line" d="M272 76V116" marker-end="url(#dg-tiers-head)"/>
<text class="dg-note is-start" x="288" y="96">roles.&lt;role&gt;.tier</text>
<rect class="dg-box" x="0" y="120" width="144" height="48" rx="4"/>
<text class="dg-label" x="72" y="144">Tier da fase</text>
<path class="dg-line" d="M148 144H180" marker-end="url(#dg-tiers-head)"/>
<rect class="dg-box" x="184" y="120" width="176" height="48" rx="4"/>
<text class="dg-label" x="272" y="144">Faixa: high</text>
<path class="dg-line" d="M364 144H396" marker-end="url(#dg-tiers-head)"/>
<rect class="dg-box is-solid" x="400" y="120" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="480" y="144">1º candidato</text>
<path class="dg-line is-dashed" d="M480 172V212" marker-end="url(#dg-tiers-head)"/>
<text class="dg-note is-end" x="464" y="192">no skip</text>
<rect class="dg-box" x="400" y="216" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="240">2º candidato</text>
</svg>
</div>
</figure>

1. **As flags vencem.** Se você rodou com `--agent`, `--model` ou `--effort`, o Yokai monta um candidato com essas flags e pula o resto desta lista.
2. **O tier do papel.** Nos outros casos, ele usa `roles.<role>.tier`, se existir. Sem isso, plan, coder, judge e seal ficam com o tier da fase, e repair, fix e triage ficam com `ultra`.
3. **A fila de candidatos.** O Yokai percorre a lista desse tier quando o turno abre. Se um candidato não consegue abrir uma sessão por estar fora do ar, limitado ou instável, o Yokai grava uma linha de skip no `ledger.jsonl` e tenta o seguinte no mesmo turno.
4. **A espera.** Um candidato pulado só é tentado de novo depois de `tiers.retry_after_secs`, que é de 3600 segundos por padrão. Se todos forem pulados, a execução para.

Nem toda falha é motivo para trocar de candidato:

| O que acontece | Como o Yokai trata |
| --- | --- |
| Um teste vermelho, ou um Build que não converge | O trabalho falhou. O candidato fica |
| Uma opção de esforço ou de velocidade que não existe | Um aviso. O turno roda |
| O agente morre no meio do turno | Uma interrupção. O turno pode se reconectar |

## Exemplo de configuração

```yaml
# .koi/yokai.yml
model_mode: tiers
tiers:
  low:
    - agent: claude
      model: haiku
  medium:
    - agent: claude
      model: sonnet
    - agent: codex          # reserva se o Claude estiver indisponível
  high:
    - agent: claude
      model: opus
  ultra:
    - agent: claude
      model: opus
      effort: max
roles:
  judge:
    tier: high
```

Com esse arquivo, uma fase `medium` é codificada com o Sonnet e revisada pelo Opus. Se o adaptador do Claude não conseguir abrir uma sessão, o turno do coder passa para o Codex com o modelo padrão dele.

`model_mode: single` significa que você escolheu One model no setup: o mesmo agente e o mesmo modelo preenchem as quatro faixas.

## Quem escolhe o tier

Com um modelo só para todos os tiers, não há o que escolher. As fases não precisam de tier, o setup não tem a etapa Phases e a execução headless não pede nada.

Quando os seus tiers usam modelos diferentes, cada fase não terminada precisa de um tier e de um motivo. A etapa Phases do setup oferece dois jeitos de preencher, e a skill opcional `/yokai assess` faz o mesmo pelo chat.

| Opção | O que faz |
| --- | --- |
| Use defaults | Preenche Medium onde falta um tier |
| Propose with the agent | Pede ao seu agente um tier e um motivo por fase |

Você aprova com Approve and continue. Uma escolha salva e completa vale como definitiva: o Yokai não pergunta de novo na execução seguinte, então reveja você mesmo quando o escopo de uma fase mudar. Uma execução headless para se uma fase estiver sem tier ou sem motivo.

| Tier | Um guia aproximado |
| --- | --- |
| `low` | Edições mecânicas com verificações claras |
| `medium` | Trabalho delimitado com bons testes |
| `high` | Mudanças entre módulos e migrações |
| `ultra` | Trabalho muito acoplado, em que mais uma tentativa falha custa caro |

[Agentes e modelos](/docs/yokai/models) sugere modelos concretos.

## O que pode dar errado

| Mensagem | O que fazer |
| --- | --- |
| `missing or incomplete phase assessment` | Os seus tiers usam modelos diferentes, e uma fase está sem `model-tier` ou sem `reason`. Complete a etapa Phases no `yokai setup` |
| `tiers.medium must list at least one candidate` | Uma faixa está com a lista vazia. Acrescente um candidato ou rode o setup de novo |
| Todos os candidatos foram pulados | O agente está sem login ou sem cota. Corrija o login, ou espere o `retry_after_secs` |
| Um aviso como `effort ... exposes no ... selection` | O candidato define `effort` em um agente sem seletor de raciocínio, quase sempre o Cursor. O turno roda mesmo assim. Remova o `effort` desse candidato |
