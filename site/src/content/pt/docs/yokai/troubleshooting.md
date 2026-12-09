# Problemas na execução

Procure uma mensagem ou um sintoma de uma execução do Yokai e encontre a causa e a correção: falhas de gate e de contrato, Build, recuperação, timeouts e sandboxes.

Comece com `yokai doctor --probe` na raiz do repositório. Depois procure o seu código de parada na primeira tabela, ou a sua mensagem nas tabelas seguintes. Para problemas de instalação e da primeira execução, veja [Problemas de instalação](/docs/koi/install#o-que-pode-dar-errado).

## Códigos de parada

Toda parada tem um código de parada. O `yokai --json` mostra o código na última linha do stdout, no registro de resultado. Ache o código nesta tabela e depois a mensagem nas tabelas abaixo.

| Código da parada | Confira primeiro |
| --- | --- |
| `gated` | A fase tem aprovação. Revise a fase e rode com `--allow-gated` |
| `board-action` | O `nextAction` em `.koi/run/BOARD.json`. Rode o verbo do Junji indicado ali |
| `gate-review-required` | Os sensores e a revisão deles, no `yokai setup` |
| `assessment-required` | Os tiers das fases, no `yokai setup` ou com `/yokai assess` |
| `budget` | O que a execução gastou. Rode de novo para continuar. O teto conta cada execução a partir do zero |
| `stall`, `contract-miss` | [Gate e contrato](#gate-e-contrato) |
| `not-converged`, `recovery-exhausted` | `.koi/run/FEEDBACK.md` e `.koi/run/saves/`, depois [Build e recuperação](#build-e-recuperação) |
| `login-required`, `refusal` | [Início do agente e login](#início-do-agente-e-login) |
| `turn-failed` | [Timeouts e telas quietas](#timeouts-e-telas-quietas) |
| `aborted` | Alguém cancelou o turno. Rode de novo quando quiser continuar |

## Gate e contrato

| Mensagem ou sintoma | Causa | Correção |
| --- | --- | --- |
| Avaliação de fase ausente ou incompleta | Os tiers usam modelos diferentes e um cartão não tem `yokai.model-tier` ou `yokai.reason` | Aprove os tiers no `yokai setup` ou com `/yokai assess` |
| Revisão do gate mudou ou falta | A barra, um sensor ou o ambiente mudou, ou um recibo antigo precisa de migração | `yokai migrate` para um recibo antigo. Senão, revise as verificações no `yokai setup` |
| A revisão de fumaça falha com erro de script | Sintaxe errada, pasta de trabalho errada, ferramenta faltando | Corrija o script ou o ambiente e teste de novo. Mantenha como estão as falhas reais do produto |
| Gate vermelho em toda fase | Uma verificação sempre falha | Rode cada script com `bash .koi/sensors/NN-nome.sh` e corrija o que ele apontar. Veja [Sensores](/docs/yokai/sensors) |
| `gate red after phase P2 (sensor …)` mesmo com o Build verde | O Seal mudou código de produto, ou um teste é instável | O cartão volta para `todo` e o `nextAction` vira `/junji next`. Corrija a causa e inicie de novo. O commit do Seal fica |
| `phase P2 marked done but produced no commit` | O agente marcou o cartão e não fez commit | Com a recuperação ligada, o Repair faz o commit se o gate estiver verde |
| `phase P2 left uncommitted changes` | Saída de build ou um arquivo perdido na árvore | O Repair ignora ruído que pode ser gerado de novo. Faça commit ou apague o resto você mesmo |
| `phase P2 made no progress in 2 runs` | Um travamento | A recuperação diagnostica. Ou divida a fase com `/junji refine` |
| Parada em uma fase com aprovação | Fases com aprovação nunca rodam por padrão | Revise a fase e inicie de novo com `--allow-gated` |
| `Both BOARD.json and BACKLOG.md exist` | Dois arquivos de progresso | Mantenha o que a execução usa |

## Build e recuperação

| Mensagem ou sintoma | Causa | Correção |
| --- | --- | --- |
| Parada antes do Seal com `FEEDBACK.md` presente | O Build não convergiu e a recuperação está desligada | Leia `.koi/run/FEEDBACK.md`. Corrija o plano ou o código, ou defina `recovery: true` |
| O Diagnose continua concedendo Build | Os sensores continuam vermelhos | Leia `.koi/run/saves/`. Corrija o plano ou a verificação. Use `--max-cost` em execuções sem supervisão |
| O juiz nunca roda | Esperado enquanto algum sensor está vermelho | Corrija primeiro o que os sensores apontam |
| O juiz bloqueia várias vezes | Um problema real, ou uma preferência que o coder não conhece | Corrija o achado, ou escreva a regra em uma skill ou em um arquivo de `build.guides` |
| Repair pulado | `recovery: false` | Ligue a recuperação, ou faça o commit manualmente |
| O Seal segurou o commit: possível segredo (`## Seal: possible secret` em `.koi/run/FEEDBACK.md`, depois `phase P2 made no progress in 2 runs`) | O Seal achou uma credencial colada no código, nas mudanças staged. Ele não faz commit e deixa o cartão em `sealing` | Nada, com a recuperação ligada: o Diagnose concede um Build que remove o valor e depois o Seal faz o commit. Com a recuperação desligada, troque o valor por uma referência à configuração e inicie de novo. Se o valor era real, troque a credencial. Veja [Credenciais fora do commit](/docs/architecture/phases#credenciais-fora-do-commit) |
| Um cartão reaberto perdeu o escopo | O Seal trocou a descrição pelo resultado | O escopo está em `.koi/run/phases/phase-NN-*.md`, e o Plan o reaproveita |

## Timeouts e telas quietas

| Mensagem ou sintoma | Causa | Correção |
| --- | --- | --- |
| `waiting on sensors…` e um fluxo quieto | Uma verificação longa está rodando | Espere, ou aumente `sensor_timeout_secs` (padrão 900) |
| `waiting` no cabeçalho, medidor parado com o Cursor | O Cursor não envia uso ao vivo | Normal. Acompanhe o fluxo |
| `HALT: agent turn … timed out` | O turno passou de `agent_timeout_secs` (padrão 1800). O Yokai pediu ao agente que parasse (`session/cancel`), esperou até 5 segundos e encerrou o adaptador | Aumente o valor, ou descubra por que o agente travou |
| Aviso: `effort … exposes no … selection` | `effort` em um agente sem seletor de raciocínio, muitas vezes o Cursor | Tire `effort` desse candidato. Use `speed` ou `session_options` |
| `cost ceiling reached`, `token ceiling reached` | `--max-cost` ou `--max-tokens` | Aumente ou retire a flag |
| Todos os candidatos pulados | Problema de cota ou de acesso em todos os candidatos | Corrija o agente, ou espere `tiers.retry_after_secs` |
| Aviso: `max_tokens: the work is partial — continuing in the same session (1/2)` | O agente bateu no limite de saída ou de requisições antes de terminar | Nada. O yokai pede que ele continue, no máximo duas vezes |
| `the agent stopped on max_tokens again after 2 continuation(s) …` | Ainda parcial depois de duas continuações | O turno falha como qualquer falha do agente (`r` retoma). Divida a fase ou aumente o limite do próprio agente |
| `stopping — sent session/cancel to the agent; waiting up to 11s …` | Você apertou `x` (ou `q`) durante um turno do agente | Espere a parada limpa, ou aperte a tecla de novo para encerrar na hora |
| `the agent did not stop in time — killed it` | O agente ignorou o `session/cancel` por 11 segundos | Nada. A sessão fica guardada e `r` retoma |

## Início do agente e login

Se o agente não está instalado, veja [Configurar o agente](/docs/koi/agents#se-não-funcionar).

| Mensagem ou sintoma | Causa | Correção |
| --- | --- | --- |
| `` `…` (the adapter for `…`) no longer exists. Reinstall it `` | O agente instalado foi apagado depois que o Yokai o resolveu | Rode `koi agents install <nome>` de novo |
| `` the agent adapter for `…` exited during startup ``, com linhas `stderr:` | O adaptador saiu antes do handshake do ACP, muitas vezes por falta de login ou instalação quebrada | Leia as linhas `stderr:`. Rode o agente uma vez à mão |
| `` `…` needs a login before it can run … yokai stopped without retrying `` | O agente respondeu *authentication required*. O yokai para na hora: sem nova tentativa, sem outro candidato, sem outro agente | Faça login pelo próprio agente (a mensagem diz como. Veja [login dos agentes](/docs/yokai/cli#login-dos-agentes)) e rode `yokai` de novo. A mensagem lista os métodos de login quando o agente os envia |
| `` `…` refused to continue (stop reason: refusal) `` | O agente recusou a tarefa, e o próximo candidato também (ou não havia outro). Nenhum sensor rodou e nenhum reparo foi gasto | Procure no plano da fase ou no prompt algo que o agente não vai fazer, mude e rode `yokai` de novo |
| Aviso: `skip … (unreachable: adapter not installed)`, `(… adapter exited during startup)`, `(unstable: timed out)` | A busca por candidatos pulou um candidato por um motivo de início conhecido | Corrija esse agente (o `yokai doctor` mostra o handshake de cada agente), ou deixe a busca usar o próximo |
| `the agent speaks ACP protocol version …` | O adaptador fala uma versão de protocolo diferente do ACP v1 | Atualize ou fixe o adaptador numa versão que fale v1 |

## Sandbox

| Mensagem ou sintoma | Causa | Correção |
| --- | --- | --- |
| `failed to connect to the docker API` | O Docker Desktop não está rodando | Abra-o e tente de novo |
| Erro de `docker.sock` com o backend Apple | Você rodou `docker build` | Use `container build -f .koi/Dockerfile.sandbox -t <tag> .` |
| `sbx` ou `container` não encontrado | A CLI do backend não está instalada | Instale-a, ou use `--host` |
| Aviso de `container system` no doctor | O serviço Apple está parado | `container system start` |
| Agente não encontrado dentro da VM | A imagem não tem o agente | Instale-o em `.koi/Dockerfile.sandbox`, refaça o build e recrie a sandbox |
| Ferramentas iguais depois de editar o Dockerfile | A sandbox nomeada não foi recriada | Recrie-a pelo setup, ou com `sbx rm` / `container rm` |
| `image` diferente | `sandbox.image` é diferente da tag que você construiu | Use a mesma tag nos dois lugares |
| `chmod … /usr/local/bin/yokai: Operation not permitted` | A imagem Apple termina com um usuário que não é root | Termine o Dockerfile como `root` |
| A cópia para `/home/agent/.local/bin` falha (Docker) | O usuário final não consegue gravar lá | Use o usuário `agent` do template |
| `no release asset at …` ou `could not download …` | O lançador não conseguiu baixar o `yokai` para Linux desta versão | Confira a rede, ou defina `YOKAI_LINUX_BINARY`. Veja [Sandboxes](/docs/yokai/sandbox#binários-linux) |
| O login funciona no host e falha na VM (Apple) | As VMs Apple precisam de login próprio | `container exec -it yokai-<repo> opencode` e depois `/connect` |
| Erros de secret do `sbx` | Sem login, ou falta um secret | `sbx login` e depois `sbx secret set` |
| Sandbox ainda não criada (aviso do probe) | O Yokai não rodou desde que você ligou a sandbox | Rode `yokai` uma vez e depois o probe de novo |
| Falta de memória, VM lenta (Apple) | VM pequena demais | Aumente `memory` e `cpus` e recrie. O tamanho é fixado na criação |
| Janela do Gatekeeper sobre `mkfs.ext4` | O formatador que vem com o Docker Sandboxes, no primeiro `sbx create` | Abra o Docker Desktop antes. Aprove só se confiar nessa instalação do `sbx` |

## Acidentes na pasta de trabalho

| Sintoma | Causa | Correção |
| --- | --- | --- |
| `BOARD.json` sumiu no meio da execução | Um agente rodou o consolidate durante um turno | Restaure `.koi/run/` pelo Git |
| Arquivos na raiz do repositório em vez de `.koi/run/` | O agente ignorou a regra de caminhos | Mova-os e inicie de novo |

## Se nada aqui resolver

1. Rode `yokai doctor --probe` na raiz do repositório.
2. Rode cada `.koi/sensors/*.sh` manualmente.
3. Leia a última linha do `.koi/run/ledger.jsonl` e depois o `.koi/run/RECOVERY.md` e a pasta `saves/`, se existirem.
4. Em uma falha de Build, leia o `.koi/run/FEEDBACK.md`.
5. Confira as [flags da execução](/docs/yokai/run#flags-para-uma-execução) e como a [recuperação](/docs/architecture/recovery) funciona.
