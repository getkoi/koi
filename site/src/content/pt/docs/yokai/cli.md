# Comandos do Yokai

Todos os subcomandos e flags do yokai, as variáveis de ambiente que ele lê e como cada agente aceito faz login.

## Sinopse

```bash
yokai [OPTIONS]                       # prepara se preciso e executa fases
yokai setup [OPTIONS]                 # abre o assistente de preparação
yokai doctor [--probe]                # verificações somente leitura
yokai turn <agent> [prompt]           # um turno de agente fora de uma execução
yokai turn --list [agent]             # os agentes, ou os modelos de um agente
yokai migrate [--prefer legacy|new]   # converte configurações da CLI do Koi
yokai guidance sensors|assess|sandbox|turn|steer # mostra as regras da skill auxiliar
```

Não existem os subcomandos `configure`, `sensors` nem `assess`. A preparação acontece no [assistente](/docs/yokai/preparation) ou pela skill auxiliar `/yokai`.

O `setup` precisa de um terminal interativo no host e de um repositório Git. O `doctor` confere as ferramentas, os arquivos da execução, a revisão do gate, se a skill Junji está instalada (o `koi doctor` lista cada agente e a versão de cada skill) e qual `yokai` para Linux uma execução em sandbox vai usar. Também inicia o adaptador de cada agente configurado só para o handshake do ACP (sem sessão, sem prompt, sem custo) e mostra o protocolo, a versão do agente e os métodos de login. Uma falha diz se o adaptador não está instalado, caiu ao iniciar, fala outro protocolo ou estourou o tempo. Com `--probe`, também roda um turno mínimo por agente para confirmar que está logado; um erro de login mostra como entrar. O `guidance` não precisa de projeto.

## Um turno fora de uma execução

`yokai turn <agent> [prompt]` envia um prompt a um agente em uma sessão nova e mostra o que ele faz. [Passar uma tarefa a outro agente](/docs/yokai/turn) mostra como usar.

| Forma ou flag | O que faz |
| --- | --- |
| `<agent>` | Um nome verificado ou um id do registry instalado (`koi agents list`). `--agent` não é aceito |
| `[prompt]` | O prompt. Sem ele, ou com `-`, o prompt vem do stdin |
| `--list` | Mostra os agentes e se cada um está instalado. Não inicia nenhum agente |
| `--list <agent>` | Inicia esse agente, não envia prompt e mostra os modelos dele, com o padrão marcado com `*` |
| `--wait-for <arquivo>` | Mantém o agente aberto depois do turno até o arquivo existir. O arquivo precisa ser novo ou ter mudado, e não pode estar vazio. O stderr avisa uma vez que está esperando |
| `--wait-timeout <segundos>` | Limita a espera do `--wait-for` a partir do fim do turno; padrão `300` |
| `--repo`, `--model`, `--effort` | As únicas opções globais que valem |

- Não precisa de projeto preparado e não altera arquivos da execução. Nenhum gate, sensor ou juiz roda, e nada é commitado.
- O agente age sem pedir confirmação e pode editar o repositório.
- Roda sempre no host.
- O stdout usa as mesmas linhas do `--headless`. O stderr recebe uma linha de fechamento.

| Código de saída | Significado |
| --- | --- |
| `0` | O agente encerrou o turno |
| `1` | O turno falhou: agente não instalado, sem login, caiu ou estourou o tempo |
| `2` | O agente parou antes (limite de tokens ou de requisições, recusa), ou o arquivo do `--wait-for` não apareceu; o trabalho pode estar parcial |
| `141` | O leitor do stdout saiu; o turno foi cancelado |

## Opções

Todas as opções funcionam com o `yokai` sem argumentos e com o `setup`. O `turn` usa só `--repo`, `--model` e `--effort`.

| Flag | Substitui | Padrão e observações |
| --- | --- | --- |
| `--working-folder <path>` | nada | `.koi/run` |
| `--repo <path>` | nada | `.` |
| `--agent <name>` | listas de tiers | Fixa nesta execução: `claude`, `codex`, `cursor`, `opencode`, `antigravity` ou outro id do registry ACP |
| `--model <id>` | listas de tiers | Fixa nesta execução; ID opaco |
| `--effort <level>` | listas de tiers | Fixa nesta execução; nível opaco |
| `--max-iters <n>` | `build.max_iters` | `3` quando não definido em lugar nenhum |
| `--token-savings` | `token_savings` | Duas sessões por fase, com revisão obrigatória |
| `--no-token-savings` | `token_savings` | Desliga um `true` salvo |
| `--allow-gated` | nada | Autoriza fases com aprovação nesta execução; as diretrizes permanentes continuam valendo |
| `--guarded` | nada | Para em cada fase com aprovação. Isso já é o padrão; a flag continua por causa de scripts antigos |
| `--once` | nada | Executa uma fase e sai |
| `--headless` | nada | Texto simples. Também liga quando a saída não é um terminal |
| `--json` | nada | Um objeto JSON por linha no stdout, terminando com o [registro de resultado](#registro-de-resultado). Implica `--headless` |
| `--max-cost <usd>` | nada | Para antes de um turno quando a execução já gastou esse valor |
| `--max-tokens <n>` | nada | O mesmo, em tokens, para agentes que não informam custo |
| `--theme <name>` | `YOKAI_THEME` | `terminal`, `yoru`, `hiru` (`yoi` e `asa` são apelidos de `yoru`) |
| `--host` | `sandbox.enabled` | Roda no host nesta execução |
| `--detail` | nada | Mantida por compatibilidade; o setup sempre termina com uma revisão |

Códigos de saída: `0` quando a execução avançou ou terminou, `2` em uma parada no modo headless, diferente de zero em erro na verificação inicial.

## Registro de resultado

Com `--json`, cada linha do stdout é um objeto JSON. A execução é a mesma do `--headless`. Só o formato do stdout muda.

As linhas de progresso têm a forma `{"type":"text","text":"…"}`. Elas trazem o mesmo texto do `--headless`. Um objeto pode ter parte de uma linha ou várias linhas.

A última linha é o registro de resultado:

```json
{"type":"result","outcome":"halt","code":"recovery-exhausted","phase":"P3","reason":"recovery did not resolve P3 after 3 cycle(s)"}
```

| Campo | Valor |
| --- | --- |
| `outcome` | `complete` (não sobrou fase pronta), `advanced` (o `--once` avançou uma fase) ou `halt` |
| `code` | O código da parada, só em uma parada |
| `phase` | A fase em andamento, quando havia uma |
| `reason` | A frase para uma pessoa ler, só em uma parada. O texto pode mudar. O código não muda |

- O stderr e os códigos de saída são os mesmos de uma execução sem `--json`. Toda parada sai com `2`.
- Uma execução que não conseguiu começar não imprime registro. Sem registro, nenhuma fase rodou.
- O `yokai turn` ignora o `--json`.

| Código da parada | A execução parou porque |
| --- | --- |
| `gated` | A próxima fase tem aprovação e a execução não tinha `--allow-gated` |
| `board-action` | A próxima ação do quadro não é `/junji next` |
| `gate-review-required` | Os sensores faltam, ou a revisão não corresponde a eles |
| `assessment-required` | Uma fase está sem tier ou sem motivo |
| `budget` | O teto de `--max-cost` ou `--max-tokens` foi atingido |
| `stall` | Uma fase não avançou em duas execuções |
| `contract-miss` | O cartão, o commit, o gate ou a árvore falhou, e a recuperação não resolveu |
| `not-converged` | A recuperação está desligada e o Build gastou as iterações |
| `recovery-exhausted` | A recuperação gastou `recovery_cycles` em uma fase |
| `login-required` | O agente pediu login |
| `refusal` | O agente recusou, e o substituto também |
| `turn-failed` | Um turno do agente falhou ou estourou o tempo |
| `aborted` | O turno foi cancelado |

Um código publicado mantém o significado. Códigos novos podem aparecer. Trate um código desconhecido como "pergunte a uma pessoa".

[Deixar um agente cuidar das paradas](/docs/yokai/steer) mostra o que um agente faz em cada código. [Diagnóstico da execução](/docs/yokai/troubleshooting#códigos-de-parada) mostra o que conferir.

A flag `--permission` foi removida: o agente sempre age sem pedir confirmação. Tire a flag dos scripts; o Yokai a recusa como opção desconhecida. Veja [Segurança e privacidade](/docs/koi/security).

Quando `sandbox.enabled` é true e `--host` não foi passado, este processo vira o lançador e inicia um `yokai` interno na VM com `YOKAI_SANDBOX_INNER=1`.

## Variáveis de ambiente

| Variável | Para que serve |
| --- | --- |
| `YOKAI_THEME` | Tema inicial do cockpit |
| `YOKAI_REDUCED_MOTION` | `1` deixa a animação do setup parada |
| `YOKAI_SANDBOX_INNER` | Definida no supervisor dentro da sandbox; impede que ele abra outra sandbox ou o setup |
| `KOI_AGENTS_DIR` | Onde o `koi agents install` coloca os agentes e onde o Yokai procura por eles; padrão `$XDG_DATA_HOME/koi/agents` ou `~/.local/share/koi/agents` |
| `KOI_DATA_DIR` | Onde o lançador da sandbox guarda os binários Linux; padrão `~/.local/share/koi` |
| `KOI_AGENTS_DIR` | Onde `koi agents install` coloca os agentes e onde o Yokai os procura; padrão `$XDG_DATA_HOME/koi/agents` ou `~/.local/share/koi/agents` |
| `YOKAI_LINUX_BINARY` | Caminho para um `yokai` para Linux usado na sandbox; tem prioridade sobre as cópias guardadas e baixadas |
| `KOI_LINUX_BUILD_BACKEND` | Backend que `scripts/build-linux-artifacts.sh` usa em um clone do koi: `docker`, `sbx` ou `container`; não é o backend de sandbox do projeto, que é `sandbox.backend` em `.koi/yokai.yml` |
| `ANTHROPIC_API_KEY` | Chave opcional do Claude Code; o `doctor` avisa quando não está definida, mas `claude auth login` também funciona |
| `CODEX_API_KEY`, `OPENAI_API_KEY` | Chaves do Codex; `CODEX_API_KEY` tem prioridade |
| `NO_BROWSER` | `1` esconde o login do Codex pelo navegador, útil em sandbox |

## Login dos agentes

O Yokai não tem login próprio: as credenciais ficam em cada agente. Faça login antes de uma execução sem supervisão, porque uma execução sem credenciais falha logo, em vez de travar.

[Configurar o agente](/docs/koi/agents) mostra a instalação e o login de cada agente. [Registry de agentes](/docs/koi/agent-registry) explica de onde vem o binário ACP que o Yokai inicia.

O Gemini CLI e arquivos de política não são aceitos.

## Rodar a partir de um clone do koi

Para desenvolver o próprio Yokai:

```bash
cargo run -p yokai -- doctor --probe
cargo run -p yokai --
```
