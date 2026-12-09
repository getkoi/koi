# Consertar uma execução

Nem sempre tudo sai como o esperado. Veja por que a execução parou, corrija a causa e rode de novo: ela continua da última fase verificada.

Uma verificação fica vermelha, o custo bate no teto ou o terminal fecha no meio de uma fase. Em todos esses casos o Koi para, e o que já foi verificado continua salvo, porque o estado está em `.koi/run/`, no commit junto com o código.

Uma execução para por um de três motivos: ela precisa de você, você a interrompeu ou o processo caiu junto com o chat, o terminal ou a máquina. Nos três, a próxima execução continua do mesmo ponto, em qualquer sessão e com qualquer agente.

<figure class="diagram" aria-labelledby="dg-stop-caption">
<figcaption id="dg-stop-caption">Toda parada deixa o estado no disco</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-stop-caption">
<svg viewBox="0 0 560 248" width="560" height="248" role="img" aria-labelledby="dg-stop-title dg-stop-desc">
<title id="dg-stop-title">Os três motivos de parada e o caminho de volta</title>
<desc id="dg-stop-desc">Uma execução para porque precisa de você, porque você a interrompeu ou porque o processo caiu. Nos três casos, o estado fica em .koi/run/. Ao rodar de novo, a execução continua da última fase verificada.</desc>
<defs><marker id="dg-stop-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="48">Precisa de você</text>
<path class="dg-line" d="M164 48H280V100" marker-end="url(#dg-stop-head)"/>
<rect class="dg-box" x="0" y="104" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="128">Você interrompeu</text>
<path class="dg-line" d="M164 128H196" marker-end="url(#dg-stop-head)"/>
<rect class="dg-box" x="0" y="184" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="208">O processo caiu</text>
<path class="dg-line" d="M164 208H280V156" marker-end="url(#dg-stop-head)"/>
<rect class="dg-box is-solid" x="200" y="104" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="128">.koi/run/</text>
<path class="dg-line" d="M364 128H396" marker-end="url(#dg-stop-head)"/>
<text class="dg-note" x="400" y="88">última fase verificada</text>
<rect class="dg-box" x="400" y="104" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="128">Rode de novo</text>
</svg>
</div>
</figure>

Consertar leva três passos: ler o motivo, corrigir a causa e rodar de novo.

## 1. Leia o motivo

O Koi não manda notificações. O motivo fica onde a execução estava:

| Onde rodava | O que aparece |
| --- | --- |
| `/junji goal` | Um relatório no chat do agente: uma verificação vermelha, uma fase com aprovação, um subagente que falhou ou nenhuma fase restante |
| Cockpit do Yokai | `HALT` com o motivo, ou `STOPPED` depois que você apertou `x` ou o agente se desconectou |
| `yokai` headless | `⚠ halt — <motivo>` e o código de saída `2`. Com `--json`, a última linha do stdout traz também o [código de parada](/docs/yokai/cli#registro-de-resultado) |

Para ver em que ponto está o quadro, cole isto em qualquer chat no repositório:

```text
Leia .koi/run/BOARD.json e .koi/run/NOTES.md. O que já foi verificado? O que vem depois? Espere antes de mudar qualquer código.
```

Uma boa resposta cita a última fase concluída e o resultado dela, o commit que ela gerou e o próximo cartão. Por exemplo: "P1 está concluída: adicionar, concluir e apagar funcionam, 14 testes passam, commit 3c9e1f2. A próxima é a P2, persistência. nextAction é /junji next."

Se a resposta não bater com o código, peça ao agente para rodar os comandos de `CONTEXT.md › Verification bar` e conferir o último commit antes de seguir.

## 2. Corrija a causa

| O que parou a execução | O que fazer |
| --- | --- |
| Uma fase com aprovação | Leia a fase e autorize: `/junji goal --allow-gated`, `yokai --allow-gated` ou aprovando no chat com `/junji next` |
| Uma verificação vermelha ou um subagente que falhou, no `goal` | Corrija o que o relatório aponta. O `goal` nunca tenta a fase de novo sozinho |
| O teto de custo ou de tokens, no Yokai | Nada a corrigir. O teto conta cada execução a partir do zero, então basta rodar de novo |
| O Build ou a recuperação esgotaram as tentativas, no Yokai | Leia `.koi/run/FEEDBACK.md` e siga [Build e recuperação](/docs/yokai/troubleshooting#build-e-recuperação) |
| O agente pediu login | Faça o login como em [Configurar o agente](/docs/koi/agents) |
| Você interrompeu, ou o processo caiu | Nada a corrigir |

Para as outras paradas do Yokai, ache o código em [Códigos de parada](/docs/yokai/troubleshooting#códigos-de-parada). Se preferir, um [agente steer](/docs/yokai/steer) cuida de algumas paradas e pergunta a você nas outras.

## 3. Rode de novo

Comece a execução do mesmo jeito que antes:

| Onde | Como |
| --- | --- |
| No seu agente | `/junji goal` para as fases restantes rodarem sozinhas, ou `/junji next` para executar uma acompanhando de perto |
| No cockpit do Yokai | `r`, depois de uma parada pelo `x` |
| No terminal | `yokai` de novo, depois de um `HALT` ou de reiniciar a máquina |

Não existe flag `--resume`: rodar de novo é o que faz a execução continuar. Se uma fase foi interrompida no meio, o cartão mostra `planning`, `building` ou `sealing`, e as duas ferramentas continuam desse ponto com o plano da fase que já existe.

Se for trocar de agente, instale a skill Junji nele antes com `koi setup`, como em [Instalar](/docs/koi/install). O Yokai não precisa da skill.

## Quando todas as fases terminam

Essa parada não é um defeito, e é a única que sempre precisa de você. O `nextAction` vira `/junji consolidate`, e o próximo passo é testar a mudança.

| Você quer | Use |
| --- | --- |
| Um resumo para compartilhar | `/junji brief` |
| Acrescentar o que faltou | `/junji iterate`. As fases novas rodam como as outras |
| Encerrar a execução | `/junji consolidate` |

## Se não der para retomar

| O que você vê | O que fazer |
| --- | --- |
| Não há quadro | Confira a branch e se você está na raiz do repositório. Uma execução terminada pode ter sido consolidada: procure o documento que ela gravou, em geral em `specs/` |
| O agente diz que não vê `/junji` | A skill não está instalada para esse agente, ou o agente precisa ser reiniciado |
| Dois cartões estão em andamento | O `next` para e pede que você deixe só um. Decida qual fase está de fato em andamento e volte a outra para `todo` |
| A execução usa `BACKLOG.md` em vez de `BOARD.json` | É uma execução antiga, em Markdown. Peça ao agente para ler o `BACKLOG.md`, que o Junji ainda aceita |

[Execução autônoma](/docs/koi/autonomous) compara os dois jeitos de executar. [A memória fica no repositório](/docs/architecture/files) explica o que cada arquivo guarda.

## Próximas cartas

- [![](/art/verbs/goal-card.webp) goal · Encadear fases](/docs/junji/goal)
- [![](/art/verbs/brief-card.webp) brief · Ver o que foi entregue](/docs/junji/brief)
