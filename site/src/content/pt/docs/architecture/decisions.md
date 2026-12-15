# Decisões de arquitetura

Os registros de decisão de arquitetura por trás do Yokai e da convenção compartilhada .koi/, com um resumo de uma linha de cada e quais hoje são só histórico.

Decisões que mudam comportamento ficam registradas como ADRs numerados no repositório do koi. Leia quando quiser saber por que o Yokai insiste em algo, como sensores revisados ou um coder e um juiz por Build. Registros posteriores alteram ou substituem os anteriores, e as tabelas dizem quais.

## Decisões do framework

Estas tratam da convenção `.koi/` que o Junji e o Yokai compartilham. Ficam em [`docs/adr/`](https://github.com/getkoi/koi/tree/main/docs/adr).

| ADR | Decisão |
|-----|----------|
| [0004](https://github.com/getkoi/koi/blob/main/docs/adr/0004-project-home-and-run-working-folder.md) | `.koi/` é a pasta do projeto; `.koi/run/` é a pasta de trabalho que o `consolidate` remove |
| [0005](https://github.com/getkoi/koi/blob/main/docs/adr/0005-atomic-sensors-folder.md) | Um script por verificação em `.koi/sensors/` |
| [0006](https://github.com/getkoi/koi/blob/main/docs/adr/0006-method-and-backlog-filenames.md) | Os nomes de arquivo `METHOD.md` e `BACKLOG.md` |
| [0007](https://github.com/getkoi/koi/blob/main/docs/adr/0007-independent-junji-and-yokai-setup.md) | Junji e Yokai são configurados de forma independente e só se encontram pelos arquivos do repositório |
| [0008](https://github.com/getkoi/koi/blob/main/docs/adr/0008-reviewed-sensors-and-phase-assessments.md) | Sensores e avaliações de fase são revisados por uma pessoa |
| [0009](https://github.com/getkoi/koi/blob/main/docs/adr/0009-authoritative-phase-assessment-yaml.md) | Uma avaliação de fase salva é a referência |
| [0010](https://github.com/getkoi/koi/blob/main/docs/adr/0010-shared-environment-bound-gate-review.md) | A aprovação dos sensores fica presa ao ambiente de execução e é compartilhada pelo assistente e pela skill auxiliar |
| [0011](https://github.com/getkoi/koi/blob/main/docs/adr/0011-junji-repository.md) | Histórico: o Junji ficava em um repositório próprio (substituído pelo 0014) |
| [0012](https://github.com/getkoi/koi/blob/main/docs/adr/0012-assessment-tier-and-reason-only.md) | Uma avaliação de fase é um tier e um motivo, nada mais |
| [0013](https://github.com/getkoi/koi/blob/main/docs/adr/0013-format-aware-run-files.md) | Uma execução tem um plano e um arquivo de progresso; execuções novas usam `BOARD.json` e `NOTES.md` |
| [0014](https://github.com/getkoi/koi/blob/main/docs/adr/0014-one-repository.md) | O koi é um repositório só, com uma versão (o script de quadro em Node foi substituído pelo 0015) |
| [0015](https://github.com/getkoi/koi/blob/main/docs/adr/0015-koi-cli.md) | A CLI `koi` instala as skills e o Yokai na mesma versão, atualiza e diagnostica os dois, e é a ferramenta de quadro que o Junji e o Yokai compartilham |

## Decisões da execução

Estas ficam em [`crates/yokai/docs/adr/`](https://github.com/getkoi/koi/tree/main/crates/yokai/docs/adr).

| ADR | Decisão |
|-----|-------|
| [0003](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0003-native-acp-connector-only.md) | Só o conector ACP nativo (modos de permissão alterados pelo 0066; receitas por agente substituídas pelo 0073) |
| [0004](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0004-autonomous-by-default.md) | Ritmo autônomo; as aprovações humanas agora param por padrão (alterado pelo ADR-0053) |
| [0005](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0005-workspace-split-extract-acp-connector.md) | Divide a execução em um workspace; extrai o `tori` como porta compartilhada |
| [0006](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0006-tengu-self-correction-harness.md) | Tengu: um harness de autocorreção com um juiz consultivo |
| [0007](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0007-init-config-wizard-and-begin-reconnaissance.md) | Histórico do assistente de init e do levantamento do begin; responsabilidade e configurações alteradas pelo ADR-0053 |
| [0008](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0008-attributed-tui-stream-and-effects.md) | A TUI atribui o fluxo por ato; tachyonfx só na abertura |
| [0009](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0009-per-session-records-and-the-sessions-view.md) | Registros da execução por sessão; a vista de sessões mostra cada turno |
| [0010](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0010-recovery-last-look-before-halt.md) | Recuperação: um último olhar inteligente antes de uma parada virar definitiva (alterado pelo 0044) |
| [0013](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0013-project-koi.md) | Nome do projeto: koi |
| [0015](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0015-koi-setup-yokai-runner.md) | Separa o setup no `koi`; o yokai é um executor que falha cedo |
| [0016](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0016-harness-owned-turn-prompts.md) | Os prompts de turno ficam nos crates de harness |
| [0017](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0017-amabie-recovery-harness.md) | O Amabie é o harness de recuperação |
| [0019](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0019-deliverable-view.md) | Vista Deliverable: ler no cockpit os commits que comprovam a fase |
| [0022](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0022-repair-clean-tree-and-gate-dirty-attribution.md) | O Repair restaura a árvore limpa; efeitos colaterais do gate não contam como sujeira do contrato |
| [0023](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0023-four-pastel-hours.md) | Quatro horas em tons pastel (substituído pelo 0052) |
| [0024](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0024-apple-container-sandbox-backend.md) | Apple Container como segundo backend de sandbox |
| [0025](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0025-bounded-tui-stream-memory.md) | Memória limitada para o fluxo do agente na TUI |
| [0026](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0026-apple-sandbox-vm-sizing.md) | Memória e CPU da VM da sandbox Apple |
| [0027](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0027-repo-owned-sandbox-image.md) | Imagem de sandbox mantida no repositório |
| [0028](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0028-sandbox-dockerfile-scaffold.md) | Esqueleto de Dockerfile da sandbox (caminho do agente principal) |
| [0029](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0029-sensors-folder.md) | Pasta de sensores: descoberta, falha rápida, N sensores do tengu |
| [0030](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0030-init-ratatui-stepper.md) | Assistente de configuração em Ratatui; responsabilidade alterada pelo ADR-0053 |
| [0031](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0031-tengu-only-implementation.md) | O Tengu é o único caminho de implementação |
| [0032](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0032-koi-setup-owns-project-home.md) | Histórico do setup do Koi como dono da pasta do projeto; substituído pelo ADR-0053 |
| [0033](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0033-acp-session-options.md) | Opções de sessão descobertas por ACP (raciocínio e modo rápido do Cursor); `effort` é apelido de ThoughtLevel |
| [0034](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0034-adaptive-cockpit-and-timeouts.md) | FPS adaptativo no cockpit e timeouts flexíveis de agente e sensor |
| [0035](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0035-reuse-build-sensors-at-gate.md) | Reaproveita no gate os sensores verdes do Build quando o Seal não mudou a árvore do produto |
| [0036](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0036-unmark-worklog-on-gate-red.md) | Desmarca o BACKLOG quando o gate fica vermelho depois do Seal (`[done]` provisório) |
| [0037](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0037-phase-rail.md) | Trilho de fases do cockpit: plan→coder→sensors→judge→seal→gate |
| [0038](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0038-multi-agent-role-profiles.md) | Perfis de papel com vários agentes e vários modelos |
| [0039](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0039-yokai-owns-build-and-recovery.md) | O yokai é dono do ciclo de Build e da recuperação (substitui 0006, 0016, 0017, 0031) |
| [0040](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0040-worklog-act-status.md) | Marcadores de status de ato no backlog (`[todo]` `[planning]` `[building]` `[sealing]` `[done]`; prefixo `[gated]`) |
| [0041](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0041-tui-resume-after-abort.md) | `[r]` na TUI depois de interrupção ou desconexão; religação ACP à sessão ao vivo |
| [0042](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0042-terminal-theme.md) | O tema `terminal` herda a paleta do emulador (altera o 0023) |
| [0043](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0043-judge-reads-context-skills.md) | O juiz (e o coder e o seal enxutos) leem CONTEXT › Skills |
| [0044](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0044-recovery-continue-and-saves.md) | Ciclo de continuação da recuperação e saves (altera o 0010) |
| [0045](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0045-swarm-inside-build.md) | Histórico: paralelismo opcional dentro de um ato de Build (alterado pelos 0047 e 0048) |
| [0046](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0046-swarm-cockpit-roster.md) | Histórico: uma lista no cockpit durante o paralelismo |
| [0047](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0047-per-phase-build-strategy.md) | Histórico: uma estratégia de build por fase |
| [0048](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0048-swarm-every-iteration.md) | Histórico: paralelismo em toda iteração de Build |
| [0049](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0049-model-tiers.md) | Tiers de modelo: listas de candidatos, busca ao abrir o turno, linhas de skip |
| [0050](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0050-token-savings.md) | Economia de tokens: conversas reutilizáveis de implementação, revisão e seal por fase |
| [0051](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0051-two-session-savings-and-context-display.md) | Economia com duas sessões, barras de contexto por sessão e registro da recuperação |
| [0052](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0052-two-pastel-hours.md) | Duas horas em tons pastel (yoru / hiru); yoi e asa são apelidos de yoru |
| [0053](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0053-owned-onboarding-and-reviewed-gate.md) | O Yokai é dono da preparação inicial e de um gate executável revisado (substitui 0015 e 0032) |
| [0054](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0054-skill-backed-preparation.md) | Preparação de sensores e avaliação de fases apoiadas nas políticas da skill auxiliar |
| [0055](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0055-authoritative-assessment-mapping.md) | Escolhas de fase aprovadas pela skill auxiliar são aceitas como estão |
| [0056](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0056-tui-preparation-wizard.md) | Um assistente no terminal cuida da preparação interativa |
| [0057](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0057-sequential-preparation.md) | A preparação pede decisões uma etapa por vez |
| [0058](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0058-flow-pace.md) | O ritmo contínuo é o caminho feliz |
| [0059](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0059-discoverable-project-setup.md) | O `yokai setup` usa o mesmo motor de preparação do início e do cockpit |
| [0060](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0060-explicit-assessment-review.md) | Avaliações novas e editadas pedem aprovação explícita |
| [0061](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0061-setup-timeline-and-final-review.md) | Linha do tempo do setup, escolha do estilo de modelo e uma revisão final com Start run |
| [0062](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0062-remove-swarms.md) | Toda fase de Build é um coder e um juiz (substitui do 0045 ao 0048) |
| [0063](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0063-json-board-progress.md) | As edições de progresso seguem o formato do quadro da execução; quadros JSON são travados e substituídos de forma atômica |
| [0064](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0064-download-release-linux-yokai.md) | As sandboxes baixam o yokai Linux da release em vez de compilá-lo a partir de um checkout (altera o 0024 e o 0027) |
| [0065](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0065-headless-closed-pipe-stops-the-run.md) | Um pipe de stdout fechado para uma execução headless (alterado pelo 0071) |
| [0066](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0066-autonomous-permission-and-non-retention.md) | O agente sempre age sem pedir confirmação; o Tori não guarda nem filtra nada (altera o 0003; confirmado pelo 0072) |
| [0067](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0067-latest-acp-sdk-on-stable-protocol-v1.md) | Seguir o major mais novo do SDK do ACP, falando o protocolo v1 estável |
| [0068](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0068-acp-v1-correctness-graceful-cancel-and-close-policy.md) | O Tori cumpre os deveres do ACP v1: handshake conferido, falhas tipadas, cancelamento gracioso, `session/close` restrito |
| [0069](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0069-tori-progress-events-tool-call-lifecycle-bounded-and-coalesced.md) | O Tori informa chamadas de ferramenta, planos e atualizações da sessão como eventos limitados e agrupados |
| [0070](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0070-stop-reason-policy.md) | Política do yokai para o motivo de parada: continua turnos parciais, para em login e recusa |
| [0071](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0071-graceful-abort.md) | Abortar para o agente com cuidado primeiro; abortar de novo força |
| [0072](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0072-no-acp-traffic-log.md) | Sem gravação do tráfego ACP: o Tori grava só o identificador da sessão; para ver o tráfego de um adaptador, use um script intermediário por fora |
| [0073](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0073-agents-from-the-acp-registry.md) | Os agentes vêm do registry ACP, instalados de forma explícita pelo `koi agents`, com checksums que falham fechado; o seu binário no `PATH` tem prioridade e o Tori continua sem rede |
| [0074](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0074-secrets-check-in-layers-by-prompt.md) | Checagem de segredos em camadas, por prompt: coder, juiz, Seal e recuperação mantêm credenciais fora do commit da fase, só nas mudanças da fase; influência sobre um agente, não garantia |
| [0075](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0075-setup-asks-before-agent-turns-and-hides-unused-steps.md) | O setup não inicia turno de agente sem pedido e mostra só as etapas que o projeto precisa; tiers de fase só são exigidos quando os tiers usam modelos diferentes |
| [0076](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0076-one-off-agent-turn.md) | `yokai turn`: um turno de agente fora de uma execução; papel de escrita, sem gate, sem commit e sem sessão guardada |
| [0077](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0077-tori-waits-for-subagents.md) | O Tori anuncia `subagents`, acompanha as sessões filhas e mantém o turno aberto até nenhuma filha estar trabalhando |
| [0078](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0078-keep-the-agent-open-for-background-work.md) | Quem chama pode manter o agente aberto depois do turno; `yokai turn --wait-for <arquivo>` espera trabalho terminado em segundo plano |
| [0079](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0079-turn-list-and-skill-operation.md) | `yokai turn --list` mostra agentes e modelos; a skill auxiliar ganha a operação `/yokai turn` |
| [0080](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0080-prompt-files-for-every-turn.md) | Todo prompt de turno é um arquivo em `prompts/`; o texto compartilhado é incluído uma vez e os turnos de proposta recebem só a metade de proposta de uma política |
| [0081](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0081-default-limits-for-build-and-recovery.md) | O Build e a recuperação têm limite por padrão: 3 iterações e 3 ciclos; `unlimited` remove o limite |
| [0082](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0082-steer-agent-and-halt-codes.md) | Toda parada tem um código estável e o `yokai --json` termina com um registro de resultado; um agente steer pode agir numa parada, seguindo uma tabela fixa |
| [0083](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0083-first-setup-from-chat.md) | A operação `setup` da skill auxiliar prepara um projeto pelo chat: encontra e instala o agente, salva as configurações e faz as revisões, sem comando novo |

As decisões de empacotamento do próprio Junji estão em [`docs/adr/junji/`](https://github.com/getkoi/koi/tree/main/docs/adr/junji), fora da skill instalada.
