# Resumo dos comandos

Todos os comandos do koi, verbos do Junji e comandos do Yokai em uma página, com o arquivo que cada um lê ou grava.

## Instalação (Koi 1.0 alpha)

<!-- x-release-please-start-version -->
```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.11/koi-installer.sh | sh
```
<!-- x-release-please-end -->

```bash
koi setup                 # escolhe agentes; instala junji, a skill auxiliar do yokai e o yokai
koi setup --yes           # o mesmo com os padrões, sem perguntas (CI)
koi doctor                # versões, skills por agente, PATH, yokai doctor
koi update                # koi + yokai mais novos e, depois, sincroniza as skills
koi agents list           # agentes ACP: verificados, não verificados, onde cada um resolve
koi agents install claude # instala um agente do registry ACP (com checksum)
koi agents update         # atualiza os agentes que o koi instalou (nunca durante uma execução)
koi agents remove claude  # esquece uma instalação e apaga os arquivos dela
koi board status          # próxima ação e fase selecionada do quadro (JSON)
koi board move            # um passo do fluxo; --outcome "…" ao selar
yokai doctor --probe      # confere também o login do agente
```

`npx skills add getkoi/koi --skill junji` (ou `--skill yokai`) instala uma skill sem o `koi setup`. No Claude Code, as skills também são plugins:

```text
/plugin marketplace add getkoi/koi
/plugin install junji@getkoi
```

## Junji, no seu agente

```text
/junji begin                 cria .koi/run/ e examina o repositório
/junji research <pergunta>   notas com fontes em .koi/run/researches/
/junji design <tarefa>       contrato visual em .koi/run/DESIGN.md
/junji plan <mudança>        PLAN.md (ou --html para PLAN.html) e a barra de verificação
/junji grill                 outra rodada de perguntas sobre o plano
/junji refine                fases como cartões no BOARD.json
/junji next                  executa uma fase; --subagent a executa em um filho isolado
/junji brief                 resumo no chat do que está pronto; não grava nada
/junji goal --until P4       executa as fases uma a uma até a P4; --review, --allow-gated
/junji review                revisa a branch; --base main; os achados viram fases
/junji iterate <pedido>      acrescenta fases depois que todas terminaram
/junji consolidate           grava o documento final e remove .koi/run/
```

`research`, `design`, `grill`, `brief` e `goal` nunca mudam o `nextAction`.

## Yokai, no seu terminal

```bash
yokai setup --once        # assistente e, depois, no máximo uma fase
yokai                     # executa fases com as configurações salvas
yokai --once              # executa uma fase
yokai --headless          # saída em texto simples; sai com 2 ao parar
yokai --allow-gated       # autoriza fases com aprovação nesta execução
yokai --host              # ignora a sandbox nesta execução
yokai --max-cost 5        # para antes de um turno quando gastar US$ 5
yokai doctor [--probe]    # verificações somente leitura
yokai migrate             # converte config.yml e sandbox.yml antigos
yokai guidance sensors    # mostra a política da skill auxiliar (também assess, sandbox, turn)
yokai turn codex "..."     # um turno de agente fora de uma execução
yokai turn --list [agent] # os agentes, ou os modelos de um agente
```

No cockpit: `w` alterna as vistas, `x` para, `r` retoma, `p` abre o setup, `t` muda o tema, `q` sai.

## Arquivos

| Arquivo | Guarda |
| --- | --- |
| `.koi/run/BOARD.json` | `nextAction` e os cartões das fases |
| `.koi/run/CONTEXT.md` | Barra de verificação, decisões travadas, diretrizes permanentes |
| `.koi/run/NOTES.md` | Decisões que seguem adiante |
| `.koi/yokai.yml` | Configurações do Yokai e revisão do gate |
| `.koi/run/yokai.yml` | Configurações do Yokai só para este trabalho |
| `.koi/sensors/*.sh` | Verificações revisadas |

Detalhes completos: [Comandos do Yokai](/docs/yokai/cli), [Verbos do Junji](/docs/junji), [O que fica em .koi/](/docs/architecture/files).

## Próximas cartas

- [![](/art/verbs/next-card.webp) next · Executar uma fase](/docs/junji/next)
- [![](/art/verbs/goal-card.webp) goal · Executar uma sequência de fases](/docs/junji/goal)
