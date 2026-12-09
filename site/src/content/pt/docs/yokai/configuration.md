# Configuração

Cada configuração do Yokai: onde fica, qual é o padrão e qual valor vence quando o arquivo do projeto, o arquivo do trabalho e uma flag discordam.

## Onde ficam as configurações

<figure class="diagram" aria-labelledby="dg-layers-caption">
<figcaption id="dg-layers-caption">Quatro camadas, e a última vence</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-layers-caption">
<svg viewBox="0 0 560 104" width="560" height="104" role="img" aria-labelledby="dg-layers-title dg-layers-desc">
<title id="dg-layers-title">As camadas das configurações do Yokai</title>
<desc id="dg-layers-desc">As configurações vêm de quatro camadas: os padrões internos, o arquivo do projeto, o arquivo deste trabalho e as flags. Cada camada vence a anterior.</desc>
<defs><marker id="dg-layers-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<text class="dg-note" x="280" y="8">cada camada vence a anterior</text>
<rect class="dg-box" x="0" y="24" width="128" height="48" rx="4"/>
<text class="dg-label" x="64" y="48">Padrões</text>
<text class="dg-note" x="64" y="88">internos</text>
<path class="dg-line" d="M130 48H141" marker-end="url(#dg-layers-head)"/>
<rect class="dg-box" x="144" y="24" width="128" height="48" rx="4"/>
<text class="dg-label" x="208" y="48">Projeto</text>
<text class="dg-note" x="208" y="88">.koi/yokai.yml</text>
<path class="dg-line" d="M274 48H285" marker-end="url(#dg-layers-head)"/>
<rect class="dg-box" x="288" y="24" width="128" height="48" rx="4"/>
<text class="dg-label" x="352" y="48">Este trabalho</text>
<text class="dg-note" x="352" y="88">.koi/run/yokai.yml</text>
<path class="dg-line" d="M418 48H429" marker-end="url(#dg-layers-head)"/>
<rect class="dg-box is-solid" x="432" y="24" width="128" height="48" rx="4"/>
<text class="dg-label is-reverse" x="496" y="48">Flags</text>
<text class="dg-note" x="496" y="88">uma execução</text>
</svg>
</div>
</figure>

| Camada | Arquivo | Duração |
| --- | --- | --- |
| Padrões internos | Nenhum | Sempre |
| Configurações do projeto | `.koi/yokai.yml` | Mantidas entre um trabalho e outro |
| Configurações do trabalho | `.koi/run/yokai.yml` | Apagadas pelo `consolidate` |
| Flags | A linha de comando | Uma execução |

O `yokai setup` grava esses arquivos para você e mantém os campos que você não editou. Você também pode editá-los manualmente.

Quando duas camadas definem o mesmo campo, estas regras decidem o resultado:

| Valor | Como combina |
| --- | --- |
| Um mapa, como `roles`, `session_options`, `sandbox` ou as faixas de tier | Mesclado campo a campo |
| Uma lista, como os candidatos de um tier | Substituída inteira, então a lista mantém a ordem |
| `null` | Volta o valor ao padrão |
| `[]` | Esvazia de propósito uma lista como `build.guides`. Uma lista de tier vazia é inválida |

## Exemplo

```yaml
# .koi/yokai.yml
model_mode: single
agent: codex
agent_timeout_secs: 1800
sensor_timeout_secs: 900
build:
  judge: true
  max_iters: 5
sandbox:
  enabled: false
```

```yaml
# .koi/run/yokai.yml  (só este trabalho)
build:
  max_iters: 3
```

`yokai --once --max-iters 2` usa 2. O próximo `yokai` sem flags usa 3. Depois que o `consolidate` apaga o arquivo do trabalho, o trabalho seguinte usa 5. A revisão fica ligada o tempo todo, porque `build.judge` vem do arquivo do projeto.

## Referência das configurações

| Campo | Valores | Padrão |
| --- | --- | --- |
| `agent`, `model`, `effort` | Nome do agente. ID de modelo opaco. Nível de esforço opaco | `claude`. Os padrões do agente. Usados para preencher as faixas de tier que você deixar de fora |
| `model_mode` | `single` ou `tiers` | Deduzido das faixas. Lembra a primeira escolha feita no setup |
| `tiers.low` … `tiers.ultra` | Listas ordenadas de candidatos | Preenchidas a partir de `agent` / `model` |
| `tiers.retry_after_secs` | Segundos | `3600` |
| `roles.<role>.tier` | `low`, `medium`, `high`, `ultra` para `plan`, `coder`, `judge`, `seal`, `triage`, `repair`, `fix` | O tier da fase para os quatro primeiros, `ultra` para os três últimos |
| `session_options` | Mapa de nome de opção ACP para valor, por exemplo `Mode: agent` | Vazio |
| `agent_timeout_secs` | Segundos por turno de agente | `1800` |
| `sensor_timeout_secs` | Segundos por script de sensor | `900` |
| `token_savings` | `true`, `false` | `false` |
| `recovery` | `true`, `false` | `true` |
| `recovery_cycles` | Ciclos de Diagnose por fase em cada execução. `unlimited` quer dizer sem limite | `3` |
| `build.max_iters` | Iterações por Build. `0` quer dizer nenhuma, `unlimited` quer dizer sem limite | `3` |
| `build.judge` | `true`, `false` | `true` |
| `build.guides` | Caminhos de arquivo ou instruções curtas para o coder | `[]` |
| `sandbox.enabled` | `true`, `false` | `false` |
| `sandbox.backend` | `docker`, `apple` | `docker` |
| `sandbox.image`, `sandbox.name` | Tag da imagem. Nome da sandbox | O nome padrão é `yokai-<pasta do repositório>` |
| `sandbox.memory`, `sandbox.cpus` | Tamanho da VM Apple | `8g`, `4` |
| `gate_review` | Gravado pelo setup depois que você aprova as verificações | nenhum |

Um candidato tem `agent` e, se você quiser, `model`, `effort` e `speed`. `speed` é uma opção de sessão opaca, aplicada como `fast` naquele turno. Um nome de papel desconhecido gera erro.

Estas escolhas só existem como flags e nunca entram nos arquivos: `--max-cost`, `--max-tokens`, `--once`, `--headless`, `--host`, `--allow-gated` e `--theme`.

## Tiers das fases

O tier revisado de cada fase fica no cartão dela, no `BOARD.json`, e não nestes arquivos:

```json
"yokai": { "model-tier": "high", "reason": "Cross-module state migration with recovery invariants." }
```

Execuções antigas em Markdown guardam a mesma escolha no arquivo do trabalho, em `phases.<id>.tier` e `phases.<id>.reason`. Um quadro com cartões JSON e mapeamentos de fase em YAML ao mesmo tempo é um conflito que você precisa resolver.

[Tiers de modelo](/docs/architecture/models#quem-escolhe-o-tier) explica quem escolhe o tier e quando o Yokai pede um.

## Economia de tokens

`token_savings: true`, ou `yokai --token-savings` em uma execução, mantém duas sessões de agente por fase em vez de uma por turno.

| Sessão | Turnos que a dividem | Escolhida por |
| --- | --- | --- |
| Código | O Plan, todos os turnos do coder, o Seal e os turnos de Fix e Repair da recuperação | O papel do coder |
| Revisão | Todos os turnos do juiz e o turno de Diagnose da recuperação | O papel do juiz |

O modo muda outras três coisas:

- **A revisão sempre roda,** mesmo com `build.judge: false`.
- **Os tiers separados de plan, seal e dos papéis de recuperação são ignorados.**
- **Todos os papéis são instruídos a não delegar a subagentes.**

Duas é a contagem normal, e não um limite rígido. Se uma sessão não pode ser retomada ou fica sem contexto, o Yokai abre uma substituta com o contexto completo. A fase seguinte começa sessões novas.

O modo evita recarregar o contexto a cada turno, e não promete uma economia específica. Como exemplo, sem ele uma fase com uma revisão rejeitada abre seis sessões: planejar, codificar, revisar, corrigir, revisar de novo, fechar. Com a economia de tokens, esses seis turnos dividem duas. A [vista Sessions](/docs/yokai/tui#vistas) mostra quais turnos dividiram uma sessão.

## Arquivos e chaves antigos

| Você tem | O que fazer |
| --- | --- |
| `.koi/run/config.yml` ou `.koi/sandbox.yml`, da CLI do Koi | Rode `yokai migrate`. Veja [Migrar da CLI do Koi](/guias/migrate-cli) |
| `.koi/run/tengu.yml` | Ele não é mais lido, e o `yokai doctor` avisa sobre ele. Mova as chaves para `build:` e apague o arquivo |
| `build.judge_model` | Obsoleto. Use `roles.judge.tier` |
| `permission:` | Removida. O Yokai avisa, ignora a chave e a tira na próxima vez que o setup salvar |
| Um bloco `swarm:` ou `phases.*.strategy` | Ignorado, e removido no próximo salvamento |

## O que pode dar errado

| O que você vê | O que fazer |
| --- | --- |
| Uma configuração parece ignorada | Uma camada posterior a substitui. Confira o `.koi/run/yokai.yml` e as flags que você passou |
| `tiers.medium must list at least one candidate` | Você escreveu `medium: []`. Remova a chave para herdar, ou acrescente um candidato |
| O setup mudou campos que você não tocou | Ele deveria mantê-los. Compare com o Git e reporte |
| A revisão do gate fica inválida depois de editar `sandbox` | Uma mudança de ambiente pede um novo teste dos sensores existentes no setup |

[A memória fica no repositório](/docs/architecture/files) lista os registros que o Yokai grava durante uma execução.
