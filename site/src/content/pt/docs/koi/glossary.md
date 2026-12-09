# Glossário

As palavras que o Junji e o Yokai usam, o que cada uma quer dizer e a palavra com que ela costuma ser confundida.

| Termo | O que significa | Não confunda com |
| --- | --- | --- |
| Koi | O sistema inteiro e a convenção da pasta `.koi/`. | O comando `koi`, que instala, atualiza e confere as skills e o Yokai, e move os cartões do quadro |
| Junji | A skill do método que o seu agente carrega. Doze verbos. | Yokai, o programa |
| Yokai | O programa que executa fases sem supervisão e as verifica. | A skill auxiliar `/yokai`, que só prepara sensores, tiers e sandboxes |
| Tori | A biblioteca dentro do Yokai que conversa com os agentes por ACP. | O adaptador ACP, a peça do lado do agente |
| Agente | A ferramenta de código que faz o trabalho: Claude Code, Codex, Cursor CLI, OpenCode, Google Antigravity. | Modelo, o LLM que o agente usa |
| Registry ACP | A lista pública de agentes ACP e das releases deles. O `koi agents install` instala a partir dela, com checksum. | O seu `PATH`, que sempre tem prioridade |
| Agente verificado | Um dos cinco agentes que o koi testa: `claude`, `codex`, `cursor`, `opencode`, `antigravity`. Os outros ids do registry são não verificados. | Um agente instalado |
| Trabalho (effort) | Uma mudança, do `begin` ao `consolidate`. Os arquivos dela ficam em `.koi/run/`. | Effort, a opção de nível de raciocínio de um modelo |
| Fase | Um pedaço do trabalho pequeno o bastante para ser verificado sozinho. Um cartão no quadro. | Ato, uma parte da fase |
| Quadro | `.koi/run/BOARD.json`: o `nextAction` e os cartões das fases em ordem. Execuções antigas em Markdown usam `BACKLOG.md`. | O plano, que explica o porquê |
| Barra de verificação | Os comandos em `CONTEXT.md` que toda fase precisa passar. | Um sensor, que é um script |
| Sensor | Um script em `.koi/sensors/` que roda uma verificação. Saída 0 quer dizer que passou. | O gate |
| Gate | O resultado de todos os sensores juntos: verde só se todos passarem. | Uma fase com aprovação |
| Fase com aprovação | Um cartão com `"gated": true`. Nunca roda sem a aprovação explícita de uma pessoa. | O gate |
| Ato | Plan, Build ou Seal: as três partes de uma fase no Yokai. | Iteração |
| Iteração | Um turno do coder, depois os sensores e, se estiverem verdes, um turno do juiz. | `/junji iterate`, que acrescenta fases |
| Juiz | Um turno de agente somente leitura que revisa o diff de uma iteração. Pode bloquear, nunca aprovar. | `/junji review`, que revisa uma branch inteira |
| Turno | Um prompt para o agente e o trabalho dele até parar. | Sessão, a conversa ACP em que o turno roda |
| Contrato | Os quatro fatos que o Yokai confere depois de uma fase: cartão `done`, commit novo, gate verde, árvore limpa. | O relato do agente |
| Tier | Uma faixa de capacidade para uma fase: low, medium, high ou ultra. | Um modelo |
| Pasta do projeto | `.koi/`, mantida entre um trabalho e outro. | A pasta de trabalho, `.koi/run/`, apagada pelo `consolidate` |

## Termos do Yokai

Estes termos são só do Yokai. A fonte de verdade deles é o [`crates/yokai/CONTEXT.md`](https://github.com/getkoi/koi/blob/main/crates/yokai/CONTEXT.md).

| Termo | O que significa |
| --- | --- |
| Driver | O aplicativo Yokai inteiro: cockpit, supervisor e conectores. |
| Supervisor | O ciclo que escolhe a próxima fase, a executa, confere o contrato e decide continuar, parar ou terminar. Ele espera cada turno e não distribui trabalho em paralelo. |
| Conector | A porta que roda um turno contra um agente e transmite o progresso. Hoje é o cliente ACP do Tori ([Tori, o conector](/docs/architecture/tori)). |
| Adaptador ACP | O programa do lado do agente que fala ACP. O Claude Code e o Codex precisam de um separado. O Cursor e o OpenCode já o têm embutido. O do Antigravity vem do registry ACP. |
| Lançamento do agente | O programa, os argumentos e o ambiente que o Yokai entrega ao Tori para um agente: o binário ACP no `PATH` ou, se não houver, uma versão do `koi agents install`. |
| Instalação de agente | Uma versão de um agente que o `koi agents install` baixou do registry ACP, conferiu contra o checksum e registrou no `installed.json`. Nunca acontece durante uma execução. |
| Turno | Um prompt para o agente e o trabalho dele até parar. |
| Sessão | A conversa ACP em que um turno roda, com um `session_id`. Normalmente uma por turno. A economia de tokens as compartilha dentro de uma fase. |
| Sessão ao vivo | O identificador de sessão `.koi/run/live-session.json`: id da sessão, agente e papel do turno em andamento, para um turno interrompido poder se religar. Apagado quando o turno termina sem erro. Fica fora dos commits. |
| Postura de permissão | Como o Tori responde aos pedidos de permissão do agente: aprova tudo para os papéis que escrevem e só leituras, buscas e fetch para os papéis somente leitura. Fixa por papel. Não é configuração. |
| Ato | Plan, Build ou Seal. Plan e Seal têm um turno cada. O Build tem vários. |
| Iteração | Uma passada do Build: turno do coder, sensores e, se os sensores estiverem verdes, um turno do juiz. |
| Juiz | Um turno somente leitura que revisa o diff de uma iteração. Achados bloqueantes vetam a convergência. Ele nunca a concede. |
| Guia | Instruções fixas dadas ao coder antes de ele agir, vindas de `build.guides`. |
| Fio de feedback | `FEEDBACK.md`, o registro só de acréscimo dos achados dos sensores e do juiz. Só o Yokai grava nele. |
| Especificação | Aquilo para onde o Build converge. Com o Junji, é o plano da fase. |
| Orçamento | O limite de iterações, `build.max_iters`. 3 quando não definido. Sem limite só com `unlimited`. |
| Veredito | O resultado do Build: `converged` ou `not-converged`. Nunca "done". |
| Contrato | Os quatro fatos conferidos depois de uma fase: cartão `done`, commit novo, gate verde, árvore limpa. |
| Travamento | Uma fase que duas execuções novas seguidas não conseguem avançar. |
| Recuperação | O ciclo que trata uma falha de contrato ou de Build em vez de parar. |
| Repair | Ajuste de registro quando o gate está verde: fazer commit, ignorar ruído ou marcar o cartão como `done`. |
| Diagnose | O turno somente leitura da recuperação. Indica `fix`, `repair` ou `grant_build`. Usa o papel `triage`. |
| Fix | O turno da recuperação que edita arquivos da execução em `.koi/`, nunca código de produto. |
| Save | Um episódio de recuperação em `.koi/run/saves/`. Um registro, não um snapshot. |
| Candidato | Um agente, com modelo, esforço e velocidade opcionais, na lista ordenada de um tier. |
| Skip | Um candidato que não conseguiu abrir sessão: inacessível, limitado ou instável. Tentado de novo depois de `retry_after_secs`. |
| Ledger da execução | `ledger.jsonl`: uma linha por execução de fase, mais as linhas de skip. |
| Registro de sessões | `sessions.jsonl`: uma linha por turno. |
| Fluxo do agente | O texto ao vivo no cockpit para a fase atual. Tem tamanho limitado e é limpo a cada fase. |
| Trilho de fases | A faixa do cockpit `plan → coder → sensors → judge → seal → gate`. |
| Entrega | O intervalo de commits que uma fase produziu, mostrado na vista Deliverable. |
| Parado | Você apertou `x`, ou o agente foi interrompido. `r` continua. |
| Parando | Depois de `x` ou de sair, enquanto o agente para com cuidado (`session/cancel`, até 11 s). `x` de novo encerra na hora. |
| Motivo de parada | Como o agente terminou um turno: `end_turn`, `max_tokens`, `max_turn_requests`, `refusal` ou `cancelled`. Fica no `sessions.jsonl`. |
| Continuação | Um prompt curto na mesma sessão pedindo que o agente termine depois de uma parada parcial. No máximo duas por turno. |
| Linha de ferramenta | Uma linha do fluxo por chamada de ferramenta, reescrita no lugar até ficar pronta, falhar ou ser cancelada. |
| Plano do agente | A lista de tarefas que o agente informa enquanto trabalha. Não é o plano da fase. |
| Parada definitiva | A execução não vai continuar: teto de custo, fase com aprovação não autorizada ou falha com a recuperação desligada. |
| Código de parada | A palavra curta e estável que toda parada traz, como `gated` ou `budget`. Fica na última linha do `yokai --json`. |
| Agente steer | Um agente de código que inicia uma execução headless e age nas paradas, conforme o código. Corrige causas e repassa as decisões de uma pessoa. Não faz parte do Yokai. |
| Lançador da sandbox | O `yokai` do host que cria a VM e inicia o supervisor interno. |

Evite "passo" para qualquer um desses. Diga ato, iteração ou estação do trilho, conforme o caso.

## Próximas cartas

- [![](/art/verbs/refine-card.webp) refine · Ver como as fases entram no quadro](/docs/junji/refine)
- [![](/art/verbs/next-card.webp) next · Acompanhar uma fase pelas verificações](/docs/junji/next)
