# Tiers de modelo

O Yokai não fixa um modelo para a execução inteira. Cada fase recebe um tier de capacidade, cada tier lista candidatos de agente e modelo em ordem, e cada turno pega o primeiro candidato que abre.

## Por que tiers

Renomear um campo e redesenhar uma máquina de estados não pedem o mesmo modelo. Um tier descreve quanta capacidade uma fase precisa. As suas configurações ligam cada tier a agentes e modelos concretos. Quando um provedor muda a linha de modelos, você edita uma lista em `.koi/yokai.yml` em vez de cada fase.

O Junji sozinho não usa tiers. Quando você roda `/junji next`, a fase roda com o agente e o modelo que estiverem abertos.

## As peças

- Tier: uma de quatro faixas, `low`, `medium`, `high` ou `ultra`. O padrão é `medium`.
- Avaliação de fase: o tier escolhido para uma fase, com um motivo de uma linha, aprovado por uma pessoa. Em um quadro JSON, fica no cartão como `"yokai": {"model-tier": "high", "reason": "..."}`.
- Candidato: um agente com modelo, esforço e velocidade opcionais, como `{agent: claude, model: opus}`. Um tier guarda uma lista ordenada de candidatos. O primeiro é o preferido.
- Papel: o tipo de turno. Plan, coder, judge e seal usam o tier da fase, a menos que você os suba. Repair, fix e triage (Diagnose) usam `ultra`, a menos que você defina outro.

Um tier é uma faixa, não um modelo. O Yokai trata os IDs de modelo como textos opacos que o agente fornece. Ele nunca os interpreta.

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

1. Se você iniciou com `--agent`, `--model` ou `--effort`, o Yokai monta um candidato com essas flags e pula o resto desta lista.
2. Se não, ele encontra o tier do papel: `roles.<role>.tier`, se definido; senão o tier da fase para plan, coder, judge e seal; senão `ultra` para repair, fix e triage.
3. Ele percorre a lista de candidatos desse tier quando o turno abre. Se um candidato não consegue abrir sessão porque está inacessível, limitado por taxa ou instável, o Yokai grava uma linha de skip no `ledger.jsonl` e tenta o próximo no mesmo turno.
4. Um candidato pulado só é tentado de novo depois de `tiers.retry_after_secs` (3600 segundos por padrão). Se todos os candidatos forem pulados, a execução para.

Um teste vermelho ou um Build que não converge é o trabalho falhando, não motivo para trocar de candidato. Uma opção de esforço ou velocidade que falta gera um aviso, não um skip. Um agente que morre no meio do turno é uma interrupção, e o turno pode se religar.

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

Com este arquivo, uma fase `medium` escreve código com o Sonnet e é revisada pelo Opus. Se o adaptador do Claude não conseguir abrir sessão, o turno do coder cai para o Codex com o modelo padrão dele.

`model_mode: single` quer dizer que você escolheu One model no setup: o mesmo agente e modelo preenchem as quatro faixas.

## Quem escolhe o tier

Com um modelo só para todos os tiers não há o que escolher: as fases não precisam de tier, o setup não tem a etapa Phases e o modo headless não pede um.

Quando os tiers usam modelos diferentes, cada fase não concluída precisa de um tier e de um motivo. Na etapa Phases do setup, Use defaults preenche Medium onde falta tier, e Propose with the agent pede ao seu agente um tier e um motivo por fase. A skill auxiliar opcional `/yokai assess` faz o mesmo pelo chat. Você aprova com Approve and continue. Uma escolha salva e completa é a referência: o Yokai não pergunta de novo na próxima execução nem a compara com um hash. Reavalie você mesmo quando o escopo de uma fase mudar. Com modelos diferentes por tier, o modo headless para se uma fase não tem tier ou motivo.

Um guia aproximado: `low` para edições mecânicas com verificações claras, `medium` para trabalho delimitado com bons testes, `high` para mudanças entre módulos e migrações, `ultra` para trabalho muito acoplado em que mais uma tentativa fracassada sai cara. [Agentes e modelos](/docs/yokai/models) sugere modelos concretos.

## O que pode dar errado

- `missing or incomplete phase assessment`. Os tiers usam modelos diferentes e uma fase não tem `model-tier` ou `reason`. Abra o `yokai setup` e conclua a etapa Phases.
- `tiers.medium must list at least one candidate`. Uma faixa é uma lista vazia. Acrescente um candidato ou rode o setup de novo.
- Todos os candidatos pulados. O agente está deslogado ou sem cota. Corrija o login, ou espere `retry_after_secs`.
- Um aviso como `effort ... exposes no ... selection`. O turno roda mesmo assim, mas o candidato define `effort` em um agente sem seletor de raciocínio, muitas vezes o Cursor. Tire `effort` desse candidato.
