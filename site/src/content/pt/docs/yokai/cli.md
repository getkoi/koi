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
yokai guidance sensors|assess|sandbox|turn # mostra as regras da skill auxiliar
```

Não existem os subcomandos `configure`, `sensors` nem `assess`. A preparação acontece no [assistente](/docs/yokai/preparation) ou pela skill auxiliar `/yokai`.

O `setup` precisa de um terminal interativo no host e de um repositório Git. O `doctor` confere as ferramentas, os arquivos da execução, a revisão do gate, se a skill Junji está instalada (o `koi doctor` lista cada agente e a versão de cada skill) e qual `yokai` para Linux uma execução em sandbox vai usar. Também inicia o adaptador de cada agente configurado só para o handshake do ACP (sem sessão, sem prompt, sem custo) e mostra o protocolo, a versão do agente e os métodos de login. Uma falha diz se o adaptador não está instalado, caiu ao iniciar, fala outro protocolo ou estourou o tempo. Com `--probe`, também roda um turno mínimo por agente para confirmar que está logado; um erro de login mostra como entrar. O `guidance` não precisa de projeto.

## Um turno fora de uma execução

O `yokai turn` envia um prompt a um agente e mostra o que ele faz. Use para passar uma tarefa a outro agente a partir do shell ou de uma sessão de um agente de código.

```bash
yokai turn codex "Renomeie o tipo Order para Purchase e ajuste as chamadas"
git diff --staged | yokai turn claude --model opus -   # prompt pelo stdin
```

- Não precisa de projeto preparado e não altera arquivos da execução. Nenhum gate, sensor ou juiz roda, e nada é commitado.
- O agente age sem pedir confirmação e pode editar o repositório. Leia o diff depois.
- `--wait-for <arquivo>` mantém o agente aberto depois do turno até o arquivo existir, para agentes que terminam o trabalho em segundo plano. A ferramenta de imagem do OpenCode é um caso: `yokai turn opencode --wait-for koi.png "Gere ... e salve como koi.png"`. O arquivo precisa ser novo ou ter mudado, e não pode estar vazio. `--wait-timeout <segundos>` (padrão 300) limita a espera a partir do fim do turno.
- Das opções globais, só `--repo`, `--model` e `--effort` valem. O agente é o primeiro argumento: um nome verificado ou um id do registry instalado (`koi agents list`).
- Roda sempre no host, com uma sessão nova a cada vez.
- `yokai turn --list` mostra os agentes e se cada um está instalado. `yokai turn --list <agente>` inicia esse agente, não envia prompt e mostra os modelos dele, com o padrão marcado com `*`. Passe um desses ids em `--model`.
- A partir de um agente de código, a operação `/yokai turn` da [skill auxiliar](/docs/yokai/preparation) escolhe o agente e o modelo, escreve o prompt e confere o resultado. `yokai guidance turn` mostra as regras dela.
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
| `--max-iters <n>` | `build.max_iters` | Sem limite quando não definido em lugar nenhum |
| `--token-savings` | `token_savings` | Duas sessões por fase, com revisão obrigatória |
| `--no-token-savings` | `token_savings` | Desliga um `true` salvo |
| `--allow-gated` | nada | Autoriza fases com aprovação nesta execução; as diretrizes permanentes continuam valendo |
| `--guarded` | nada | Para em cada fase com aprovação. Isso já é o padrão; a flag continua por causa de scripts antigos |
| `--once` | nada | Executa uma fase e sai |
| `--headless` | nada | Texto simples. Também liga quando a saída não é um terminal |
| `--max-cost <usd>` | nada | Para antes de um turno quando a execução já gastou esse valor |
| `--max-tokens <n>` | nada | O mesmo, em tokens, para agentes que não informam custo |
| `--theme <name>` | `YOKAI_THEME` | `terminal`, `yoru`, `hiru` (`yoi` e `asa` são apelidos de `yoru`) |
| `--host` | `sandbox.enabled` | Roda no host nesta execução |
| `--detail` | nada | Mantida por compatibilidade; o setup sempre termina com uma revisão |

Códigos de saída: `0` quando a execução avançou ou terminou, `2` em uma parada no modo headless, diferente de zero em erro na verificação inicial.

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

O Yokai não tem login próprio. As credenciais ficam em cada agente, e o Yokai chega ao agente pelo binário ACP dele: o do seu `PATH` ou, se não houver, o que o `koi agents install` instalou. Uma execução nunca baixa um agente. Sem nenhum dos dois, ela para e mostra o comando de instalação. Veja [Agentes](/docs/koi/agents).

| Agente | Como se conecta | Login |
| --- | --- | --- |
| `claude` (padrão) | `claude-agent-acp` no `PATH`; senão, `koi agents install claude`. Dentro da sandbox, a imagem instala o `claude-agent-acp` | `claude auth login`, `claude setup-token` ou `ANTHROPIC_API_KEY` |
| `codex` | `codex-acp` no `PATH`; senão, `koi agents install codex`. Dentro da sandbox, a imagem instala o `codex-acp` | Login do ChatGPT, ou `CODEX_API_KEY` / `OPENAI_API_KEY`. Na sandbox, prefira uma chave e `NO_BROWSER=1` |
| `cursor` | `cursor-agent acp` no `PATH` (o koi não instala o Cursor: não há checksum publicado) | Credenciais do Cursor CLI |
| `opencode` | `opencode acp` no `PATH`; senão, `koi agents install opencode` | Rode `opencode` e depois `/connect` em um provedor |
| `antigravity` | `koi agents install antigravity` | O login do próprio Google Antigravity; o `yokai doctor` lista os métodos |

Qualquer outro id do registry ACP também funciona depois de instalado, marcado como não verificado. Faça login antes de uma execução sem supervisão. Uma execução sem credenciais falha logo, em vez de travar. O Gemini CLI e arquivos de política não são aceitos.

## Rodar a partir de um clone do koi

Para desenvolver o próprio Yokai:

```bash
cargo run -p yokai -- doctor --probe
cargo run -p yokai --
```
