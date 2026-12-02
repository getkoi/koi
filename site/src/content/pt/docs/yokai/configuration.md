# Configurar o Yokai

Configure o Yokai na raiz do repositório em que ele vai trabalhar. Comece pelo agente que você já usa. Depois, escolha onde os testes vão rodar e quais verificações precisam passar para uma fase terminar.

## Salvar a primeira configuração

```sh
yokai setup
```

Escolha **One model** para usar o mesmo modelo em todas as fases ou **Use tiers** para escolher conforme o trabalho. Selecione um agente autenticado e um modelo disponível na sua conta. Em **Environment**, escolha o computador local ou uma [sandbox](/docs/yokai/sandbox). No fim, **Save and exit** salva as escolhas para depois. **Start run** também inicia a execução quando o projeto está pronto.

Abra `.koi/yokai.yml` para ver o que ficou salvo. O exemplo abaixo usa o Codex com o modelo padrão do agente, no computador local. Se o arquivo já existir, edite apenas os campos que quer mudar. Preserve os sensores aprovados e as demais escolhas do projeto.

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

Os dois tempos estão em segundos. O primeiro limita cada chamada ao agente. O segundo limita cada script de verificação. Aqui, o Yokai pode fazer até cinco tentativas de implementação e verificação dentro da fase. O limite de tentativas vem do exemplo. Se você omitir `max_iters`, o Yokai não impõe esse limite.

## Mudar só o trabalho atual

Guarde em `.koi/yokai.yml` o que deve valer também no próximo trabalho. Para mudar um valor até o fim do plano atual, crie `.koi/run/yokai.yml` apenas com a diferença:

```yaml
# .koi/run/yokai.yml
build:
  max_iters: 3
```

Agora o limite é três, e a revisão continua ativa porque `build.judge` foi herdado do projeto. Para testar um limite de duas tentativas em uma única chamada:

```sh
yokai --once --max-iters 2
```

Nessa chamada vale **2**. Na seguinte volta a valer **3**. Depois que o trabalho for consolidado, o arquivo de `run/` sai e o projeto volta a usar **5**. As opções explícitas do terminal têm prioridade sobre os dois arquivos. Campos ausentes herdam o valor anterior. Uma lista nova substitui a lista inteira; por exemplo, `build.guides: []` limpa os guias herdados. Um valor `null` restaura o padrão daquele campo.

## Escolher agentes e modelos

`agent`, `model` e `effort` definem a escolha padrão. `tiers` permite dar preferência a agentes ou modelos diferentes por faixa. Por exemplo, para tentar primeiro o Codex em fases médias e recorrer ao Claude se a sessão não abrir:

```yaml
agent: codex
model_mode: tiers
tiers:
  retry_after_secs: 3600
  medium:
    - agent: codex
    - agent: claude
roles:
  judge:
    tier: high
```

As faixas são `low`, `medium`, `high` e `ultra`. Cada entrada aceita `agent` e, se necessário, `model`, `effort` e `speed`. Use valores oferecidos pelo agente. A ordem da lista define a preferência. Uma faixa omitida herda os candidatos da configuração anterior ou usa o agente padrão. Uma lista de candidatos vazia é inválida.

Neste exemplo, a revisão usa a faixa `high`. A seção `roles` também aceita configurações para `plan`, `coder`, `seal`, `repair`, `fix` e `triage`. Opções de sessão oferecidas pelo agente ficam em `session_options`. Para fixar um agente ou modelo só na chamada atual, use `--agent` ou `--model`. Veja [como escolher modelos](/docs/yokai/models).

## Ajustar a execução

| Se você quer… | Onde configurar |
| --- | --- |
| Incluir instruções do projeto em cada fase | Em `build.guides`, liste os caminhos dos guias que o agente deve consultar. |
| Revisar a implementação | `build.judge` vem ativo. Com `token_savings: true`, a revisão é obrigatória. |
| Reutilizar o contexto dentro da fase | `token_savings: true` mantém uma conversa para implementar e outra para revisar. O padrão é `false`. |
| Parar quando a fase falhar na verificação final | Use `recovery: false`. O padrão é tentar a [recuperação](/docs/architecture/recovery). |
| Mudar as permissões das ferramentas do agente | `permission` aceita `approve-all` (padrão), `approve-reads` e `deny-all`. A autorização de fases marcadas é separada. |
| Rodar os testes em Linux | Use `sandbox.enabled`, `backend` e `image`. O [guia de sandboxes](/docs/yokai/sandbox) explica como preparar e verificar a imagem. |
| Limitar custo ou tokens | Passe `--max-cost` ou `--max-tokens` no terminal. Esses limites valem só para aquela execução. |

## Conferir as mudanças

Volte a `yokai setup` para revisar a configuração. Cada fase ainda precisa de uma faixa de modelo e de uma justificativa aprovadas. Nos quadros em JSON, essas escolhas ficam no campo `yokai` do cartão. A seção YAML `phases` pertence a trabalhos antigos com quadro em Markdown.

Se você editar os scripts em `.koi/sensors/`, revise e teste os comandos no ambiente escolhido. O Yokai registra a aprovação em `gate_review`. Deixe o assistente atualizar esse registro. Para conferir o acesso ao agente e ao ambiente, rode:

```sh
yokai doctor --probe
```

Para migrar os antigos `.koi/run/config.yml` e `.koi/sandbox.yml`, consulte o [guia de migração](/docs/koi/cli). O comando `yokai migrate` preserva cópias dos arquivos originais e informa conflitos antes de aplicar valores incompatíveis.
