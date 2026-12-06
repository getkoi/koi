# Vocabulário da execução

Os termos próprios do Yokai: supervisor, conector, turno, sessão, ato, veredito, contrato, recuperação e os demais, com as palavras a evitar.

Os termos compartilhados estão no [Glossário](/docs/koi/glossary). A fonte de verdade é [`crates/yokai/CONTEXT.md`](https://github.com/getkoi/koi/blob/main/crates/yokai/CONTEXT.md).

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
| Sessão ao vivo | O identificador de sessão `.koi/run/live-session.json`: id da sessão, agente e papel do turno em andamento, para um turno interrompido poder se religar. Apagado quando o turno termina sem erro; fica fora dos commits. |
| Postura de permissão | Como o Tori responde aos pedidos de permissão do agente: aprova tudo para os papéis que escrevem e só leituras, buscas e fetch para os papéis somente leitura. Fixa por papel; não é configuração. |
| Ato | Plan, Build ou Seal. Plan e Seal têm um turno cada. O Build tem vários. |
| Iteração | Uma passada do Build: turno do coder, sensores e, se os sensores estiverem verdes, um turno do juiz. |
| Juiz | Um turno somente leitura que revisa o diff de uma iteração. Achados bloqueantes vetam a convergência. Ele nunca a concede. |
| Guia | Instruções fixas dadas ao coder antes de ele agir, vindas de `build.guides`. |
| Fio de feedback | `FEEDBACK.md`, o registro só de acréscimo dos achados dos sensores e do juiz. Só o Yokai grava nele. |
| Especificação | Aquilo para onde o Build converge. Com o Junji, é o plano da fase. |
| Orçamento | O limite de iterações, `build.max_iters`. 3 quando não definido; sem limite só com `unlimited`. |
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
