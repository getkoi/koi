# Resumo dos comandos

Todos os comandos do koi, verbos do Junji e comandos do Yokai em uma página, com o arquivo que cada um lê ou grava.

## O caminho mais comum

`/koi <a mudança que você quer>` faz esse caminho por você, um passo de cada vez. Os verbos que ele chama:

```text
/junji begin            # uma vez por trabalho
/junji plan <mudança>   # o plano e as verificações
/junji refine           # as fases no quadro
/junji next             # a primeira fase
/junji goal             # as outras fases
/junji consolidate      # o documento final
```

Para rodar as fases fora do chat, troque o `goal` por `yokai` no terminal.

## koi, no seu terminal

| Comando | O que faz |
| --- | --- |
| `koi setup` | Escolhe os agentes e instala o Junji, a skill auxiliar do Yokai e o Yokai |
| `koi setup --yes` | O mesmo com os padrões, sem perguntas. Serve para o CI |
| `koi doctor` | Confere versões, skills por agente e o PATH, e roda o `yokai doctor` |
| `koi update` | Atualiza o koi e o Yokai e depois sincroniza as skills |
| `koi try minha-branch` | Para quem contribui. Compila o koi e o Yokai de uma branch, tag, commit ou número de pull request e roda esse build no lugar da release |
| `koi try --off` | Volta para a versão instalada e as skills dela |
| `koi agents list` | Lista os agentes ACP, verificados ou não, e onde cada um resolve |
| `koi agents install claude` | Instala um agente do registry ACP, com checksum |
| `koi agents update` | Atualiza os agentes que o koi instalou. Nunca roda durante uma execução |
| `koi agents remove claude` | Esquece uma instalação e apaga os arquivos dela |
| `koi board status` | Mostra, em JSON, a próxima ação e a fase selecionada do quadro |
| `koi board move` | Avança um passo do fluxo. Ao selar, use `--outcome "…"` |

[Instalar](/docs/koi/install) traz o instalador e as opções do `koi setup`.

## Junji, no seu agente

| Verbo | O que faz |
| --- | --- |
| `/junji begin` | Cria `.koi/run/` e examina o repositório |
| `/junji research <pergunta>` | Grava notas com fontes em `.koi/run/researches/` |
| `/junji design <tarefa>` | Grava o contrato visual em `.koi/run/DESIGN.md` |
| `/junji plan <mudança>` | Grava o `PLAN.md` (ou o `PLAN.html`, com `--html`) e a barra de verificação |
| `/junji grill` | Faz outra rodada de perguntas sobre o plano |
| `/junji refine` | Grava as fases como cartões no `BOARD.json` |
| `/junji next` | Executa uma fase. Com `--subagent`, ela roda em um filho isolado |
| `/junji brief` | Resume no chat o que está pronto. Não grava nada |
| `/junji goal --until P4` | Executa as fases uma a uma até a P4. Aceita `--review` e `--allow-gated` |
| `/junji review` | Revisa a branch, e os achados viram fases. Aceita `--base main` |
| `/junji iterate <pedido>` | Acrescenta fases depois que todas terminaram |
| `/junji consolidate` | Grava o documento final e remove `.koi/run/` |

`research`, `design`, `grill`, `brief` e `goal` nunca mudam o `nextAction`.

## Yokai, no seu terminal

| Comando | O que faz |
| --- | --- |
| `yokai setup --once` | Abre o assistente e depois executa no máximo uma fase |
| `yokai` | Executa as fases com as configurações salvas |
| `yokai --once` | Executa uma fase e sai |
| `yokai --headless` | Troca o cockpit por texto simples. Sai com `2` ao parar |
| `yokai --json` | Grava um objeto JSON por linha no stdout. Implica `--headless` |
| `yokai --allow-gated` | Autoriza as fases com aprovação nesta execução |
| `yokai --host` | Ignora a sandbox nesta execução |
| `yokai --max-cost 5` | Para antes de um turno quando a execução já gastou US$ 5 |
| `yokai doctor` | Faz verificações somente leitura. Com `--probe`, confere também o login do agente |
| `yokai migrate` | Converte `config.yml` e `sandbox.yml` antigos |
| `yokai guidance sensors` | Mostra a política da skill auxiliar. Aceita também `assess`, `sandbox`, `turn`, `steer` e `setup` |
| `yokai turn codex "..."` | Roda um turno de agente fora de uma execução |
| `yokai turn --list [agent]` | Lista os agentes, ou os modelos de um agente |

No chat do seu agente, o `/yokai steer` faz o agente rodar o Yokai e [cuidar das paradas](/docs/yokai/steer).

### Teclas do cockpit

| Tecla | Ação |
| --- | --- |
| `w` | Alterna as vistas |
| `x` | Para |
| `r` | Retoma |
| `p` | Abre o setup |
| `t` | Muda o tema |
| `q` | Sai |

## Arquivos

| Arquivo | Guarda |
| --- | --- |
| `.koi/run/BOARD.json` | `nextAction` e os cartões das fases |
| `.koi/run/CONTEXT.md` | Barra de verificação, decisões travadas e diretrizes permanentes |
| `.koi/run/NOTES.md` | Decisões que seguem adiante |
| `.koi/yokai.yml` | Configurações do Yokai e revisão do gate |
| `.koi/run/yokai.yml` | Configurações do Yokai só para este trabalho |
| `.koi/sensors/*.sh` | Verificações revisadas |

Detalhes completos: [Comandos do Yokai](/docs/yokai/cli), [Verbos do Junji](/docs/junji), [A memória fica no repositório](/docs/architecture/files).

## Próximas cartas

- [![](/art/verbs/next-card.webp) next · Executar uma fase](/docs/junji/next)
- [![](/art/verbs/goal-card.webp) goal · Executar uma sequência de fases](/docs/junji/goal)
