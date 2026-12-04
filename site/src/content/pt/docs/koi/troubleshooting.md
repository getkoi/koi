# Problemas de instalação

Resolva problemas de instalação, de login do agente e da primeira execução. Para falhas durante uma execução do Yokai, veja Diagnóstico da execução.

Comece pelos doctors na raiz do repositório. Eles não mudam nada.

```bash
koi doctor              # versões, skills por agente, PATH; roda o yokai doctor em um projeto Junji
yokai doctor --probe    # também contata o agente para confirmar o login
```

Para falhas de gate, de sandbox, de Build e de recuperação durante uma execução, veja [Diagnóstico da execução](/docs/yokai/troubleshooting).

## Junji

| Sintoma | Causa | Correção |
| --- | --- | --- |
| O agente não reconhece `/junji` | A skill não está instalada para esse agente, ou o agente não foi reiniciado | Rode `koi setup` (ou `npx skills add getkoi/koi --skill junji`; no Claude Code, `/plugin marketplace add getkoi/koi` e depois `/plugin install junji@getkoi`) e reinicie o agente ou recarregue as skills |
| `/junji` sem verbo roda `begin` em um projeto que você já começou | Não há `BOARD.json` nem `BACKLOG.md` em `.koi/run/` | Confira a branch e a pasta. Uma execução consolidada não tem quadro |
| O Junji se recusa a gravar: os dois formatos de quadro existem | `BOARD.json` e `BACKLOG.md` estão os dois em `.koi/run/` | Mantenha o arquivo que a execução usa e apague o outro |
| O `next` para: duas fases em andamento | Dois cartões estão em `planning`, `building` ou `sealing` | Volte para `todo` o que não está de fato em andamento |
| Aparecem arquivos na raiz do repositório (`PLAN.md`, `phases/`) | O agente ignorou a regra de caminhos | Mova-os para `.koi/run/` e lembre o agente |
| O agente para e pede que você instale o koi | Os comandos de quadro do Junji são `koi board status` e `koi board move`, e o `koi` não está no `PATH` | Rode o comando do `koi-installer.sh` que o agente mostra (veja [Instalação](/docs/koi/install)) e depois `koi setup`. Recuse só se quiser que o agente edite o `BOARD.json` à mão |
| `koi doctor`: versão da skill diferente da do koi | A skill foi copiada por um koi mais antigo, ou por `npx skills add` de outro commit | `koi update`, ou `koi setup --sync` para copiar as skills de novo na versão atual |
| Sobrou um `BOARD.json.move.lock` | Deixado pelo antigo script de quadro em Node | Apague-o. O `koi board` trava a pasta do quadro |

## Instalação e verificação inicial do Yokai

| Sintoma | Causa | Correção |
| --- | --- | --- |
| `koi: command not found` ou `yokai: command not found` | A pasta de instalação não está no `PATH` | Adicione `~/.cargo/bin` (onde o instalador de shell coloca os dois) ao `PATH`, ou rode o instalador de novo. O `koi doctor` também aponta uma cópia antiga que vem antes no `PATH` |
| `koi doctor`: `yokai` diferente do koi | Os dois binários vêm de releases diferentes | `koi update` instala a mesma release dos dois |
| Doctor: skill `junji` não instalada | O doctor não achou a skill nas pastas de skills do agente | Rode `koi setup`. A skill auxiliar `yokai` é opcional |
| Doctor ou execução: `` `…` is not installed (… no registry install); run `koi agents install …` `` | O binário ACP do agente não está no `PATH` e o koi não o instalou | Rode o comando mostrado, por exemplo `koi agents install claude`, ou coloque o binário do próprio agente no `PATH`. Veja [Agentes](/docs/koi/agents) |
| O `koi agents install` recusa: sem checksum | O registry não publica sha256 para esse agente e ele não é uma release do GitHub (o Cursor, hoje) | Instale o agente você mesmo (`cursor-agent`, no caso do Cursor). O Yokai usa o do `PATH` |
| O `koi agents install` recusa um agente `uvx` | O koi ainda não consegue conferir pacotes Python | Instale o agente você mesmo e coloque o binário dele no `PATH` |
| Doctor: `update available … koi agents update <nome>` | O registry em cache tem uma versão mais nova que a instalada pelo koi | Rode `koi agents update <nome>` quando quiser. Uma execução nunca atualiza sozinha |
| Doctor: agente marcado como não verificado | O nome é um id do registry fora dos cinco agentes verificados | Pode funcionar, mas o koi não testa. Prefira `claude`, `codex`, `cursor`, `opencode` ou `antigravity` |
| `` `cursor` is not installed (no `cursor-agent` on PATH …) `` | O CLI do Cursor não está no `PATH` | Instale você mesmo o CLI do Cursor. O Yokai roda `cursor-agent acp`. O `koi agents install cursor` sugerido recusa, porque o Cursor não publica checksum |
| Para logo com erro do agente | O agente não está logado | Faça login pelo agente (`claude auth login`, `/connect` no OpenCode) e rode `yokai doctor --probe` |
| Doctor: working folder ✗ | Não existe `.koi/run/`, ou você não está na raiz do repositório | Rode `/junji begin`, `plan` e `refine` primeiro |
| `not a git repo` | A pasta não está dentro de um repositório Git | Rode `git init` e faça um primeiro commit |
| `` `…` is not an agent name `` | `agent` não é um dos cinco nomes nem um id do registry (espaços, maiúsculas ou caminhos não são nomes) | Use `claude`, `codex`, `cursor`, `opencode`, `antigravity` ou um id do `koi agents list`, ou escolha um agente no `yokai setup` |
| Configuração antiga encontrada | `config.yml` ou `sandbox.yml` antigos da CLI do Koi | Rode `yokai migrate` e resolva os conflitos que ele listar |
| `tiers.medium must list at least one candidate` | Uma faixa de tier é uma lista vazia | Adicione um candidato, ou rode `yokai setup` de novo |

## Próximas cartas

- [![](/art/verbs/begin-card.webp) begin · Encontrar o contexto do projeto](/docs/junji/begin)
- [![](/art/verbs/next-card.webp) next · Conferir uma fase](/docs/junji/next)
