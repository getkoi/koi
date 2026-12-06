# Configurar o Yokai

Todas as configurações do Yokai: onde ficam, qual é o padrão e qual valor vence quando o arquivo do projeto, o arquivo do trabalho e uma flag discordam.

## Onde ficam as configurações

| Camada | Arquivo | Duração |
| --- | --- | --- |
| Padrões internos | nenhum | Sempre |
| Configurações do projeto | `.koi/yokai.yml` | Mantidas entre um trabalho e outro |
| Configurações do trabalho | `.koi/run/yokai.yml` | Apagadas pelo `consolidate` |
| Flags | a linha de comando | Uma execução |

Cada camada substitui a anterior. Mapas são mesclados campo a campo, inclusive `roles`, `session_options`, `sandbox` e as faixas de tier. Listas são substituídas inteiras, então uma lista de candidatos mantém a ordem. `null` volta um valor ao padrão. `[]` esvazia de propósito uma lista como `build.guides`. Uma lista de tier vazia de forma explícita é inválida.

O `yokai setup` grava esses arquivos para você e mantém os campos que você não editou. Você também pode editá-los manualmente.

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

`yokai --once --max-iters 2` usa 2. O próximo `yokai` sem flags usa 3. Depois que o `consolidate` apaga o arquivo do trabalho, o próximo trabalho usa 5. A revisão fica ligada o tempo todo, porque `build.judge` vem do arquivo do projeto.

## Referência das configurações

| Campo | Valores | Padrão |
| --- | --- | --- |
| `agent`, `model`, `effort` | Nome do agente; ID de modelo opaco; nível de esforço opaco | `claude`; os padrões do agente. Usados para preencher as faixas de tier que você deixar de fora |
| `model_mode` | `single` ou `tiers` | Deduzido das faixas. Lembra a primeira escolha feita no setup |
| `tiers.low` … `tiers.ultra` | Listas ordenadas de candidatos | Preenchidas a partir de `agent` / `model` |
| `tiers.retry_after_secs` | Segundos | `3600` |
| `roles.<role>.tier` | `low`, `medium`, `high`, `ultra` para `plan`, `coder`, `judge`, `seal`, `triage`, `repair`, `fix` | O tier da fase para os quatro primeiros, `ultra` para os três últimos |
| `session_options` | Mapa de nome de opção ACP para valor, por exemplo `Mode: agent` | Vazio |
| `agent_timeout_secs` | Segundos por turno de agente | `1800` |
| `sensor_timeout_secs` | Segundos por script de sensor | `900` |
| `token_savings` | `true`, `false` | `false` |
| `recovery` | `true`, `false` | `true` |
| `recovery_cycles` | Ciclos de Diagnose por fase em cada execução; `unlimited` quer dizer sem limite | `3` |
| `build.max_iters` | Iterações por Build; `0` quer dizer nenhuma, `unlimited` quer dizer sem limite | `3` |
| `build.judge` | `true`, `false` | `true` |
| `build.guides` | Caminhos de arquivo ou instruções curtas para o coder | `[]` |
| `sandbox.enabled` | `true`, `false` | `false` |
| `sandbox.backend` | `docker`, `apple` | `docker` |
| `sandbox.image`, `sandbox.name` | Tag da imagem; nome da sandbox | O nome padrão é `yokai-<pasta do repositório>` |
| `sandbox.memory`, `sandbox.cpus` | Tamanho da VM Apple | `8g`, `4` |
| `gate_review` | Gravado pelo setup depois que você aprova as verificações | nenhum |

Um candidato tem `agent` e, se quiser, `model`, `effort` e `speed`. `speed` é uma opção de sessão opaca, aplicada como `fast` naquele turno. Nomes de papel desconhecidos geram erro.

Escolhas que valem só para uma execução nunca entram nesses arquivos: `--max-cost`, `--max-tokens`, `--once`, `--headless`, `--host`, `--allow-gated`, `--theme`.

A chave `permission` foi removida. O agente sempre age sem pedir confirmação ([Segurança e privacidade](/docs/koi/security)). Um arquivo antigo que ainda tem `permission:` carrega: o Yokai mostra um aviso de uma linha, ignora a chave e a remove na próxima vez que o setup salvar. Você também pode apagá-la à mão.

## Avaliações das fases

Em um quadro JSON, o tier revisado de cada fase fica no cartão dela em `BOARD.json`, não no YAML:

```json
"yokai": { "model-tier": "high", "reason": "Migração de estado entre módulos com invariantes de recuperação." }
```

Execuções antigas em Markdown guardam a mesma escolha no arquivo do trabalho:

```yaml
# .koi/run/yokai.yml
phases:
  P2:
    tier: high
    reason: Migração de estado entre módulos com invariantes de recuperação.
```

Aprove essas escolhas na etapa Phases do setup ou com `/yokai assess`. Uma escolha completa e salva é usada como está. O Yokai não pergunta de novo nem compara hashes. O modo headless para se uma fase não tem tier ou motivo. Um quadro com cartões JSON e também mapeamentos de fase em YAML é um conflito que você precisa resolver.

## Economia de tokens

`token_savings: true` (a escolha Token savings na última tela do `yokai setup`), ou `yokai --token-savings` em uma execução, mantém duas sessões de agente por fase em vez de uma por turno:

- uma sessão para o Plan, todos os turnos do coder e o Seal, escolhida pelo papel do coder;
- uma sessão para todos os turnos do juiz, escolhida pelo papel do juiz.

A recuperação também as reaproveita: o Diagnose volta à sessão de revisão, o Fix e o Repair à sessão de código. Neste modo, os tiers separados dos papéis de plan, seal e recuperação são ignorados. A revisão sempre roda, mesmo com `build.judge: false`, e todos os papéis são instruídos a não delegar a subagentes.

Duas é a contagem normal, não um limite rígido. Se uma sessão não pode ser retomada ou fica sem contexto, o Yokai abre uma substituta com o contexto completo. A fase seguinte começa sessões novas. O modo evita recarregar o contexto a cada turno. Ele não promete uma economia específica.

Sem a economia de tokens, uma fase com uma revisão rejeitada abre seis sessões: planejar, codificar, revisar, corrigir, revisar de novo, selar. Com ela, esses seis turnos dividem duas. A [vista Sessions](/docs/yokai/tui) mostra quais turnos dividiram uma sessão.

## Registros da execução

O Yokai cria estes arquivos em `.koi/run/`, e o `consolidate` os remove:

| Arquivo | Guarda |
| --- | --- |
| `ledger.jsonl` | Uma linha por execução de fase, mais linhas de skip para candidatos que não conseguiram abrir |
| `sessions.jsonl` | Uma linha por turno de agente |
| `session-reuse/` | Identificadores de sessão e marcos de uso para a economia de tokens |
| `live-session.json` | A sessão em andamento, para um turno interrompido poder se religar |
| `FEEDBACK.md` | Achados durante o Build; apagado antes do Seal quando o Build converge |
| `RECOVERY.md`, `saves/` | Índice e episódios de recuperação |

## Arquivos antigos

- `.koi/run/config.yml` e `.koi/sandbox.yml` vêm da CLI do Koi. Rode `yokai migrate`. Veja [Migrar da CLI do Koi](/docs/koi/cli).
- `.koi/run/tengu.yml` não é mais lido. O `yokai doctor` avisa sobre ele. Mova as chaves para `build:` e apague o arquivo.
- `build.judge_model` está obsoleto. Use `roles.judge.tier`.
- Um bloco `swarm:` ou `phases.*.strategy` que tenha sobrado é ignorado e removido no próximo salvamento.

## O que pode dar errado

- Uma configuração parece ignorada. Uma camada abaixo a substitui. Confira `.koi/run/yokai.yml` e as flags que você passou.
- `tiers.medium must list at least one candidate`. Você escreveu `medium: []`. Remova a chave para herdar, ou acrescente um candidato.
- O setup mudou campos que você não tocou. Isso não deveria acontecer, porque ele preserva os campos não editados. Se aconteceu, compare com o Git e reporte.
- Revisão do gate inválida depois de editar `sandbox`. Mudanças de ambiente pedem um novo teste de fumaça dos sensores existentes no setup.
