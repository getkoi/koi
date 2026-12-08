# Quando a execução para

Uma execução para quando precisa de você, quando você a interrompe ou quando a máquina cai. O estado fica no disco, então ela continua da última fase verificada, em qualquer sessão ou agente.

A ideia é a execução seguir sozinha. Ela para por um de três motivos: precisa de uma pessoa (uma fase com aprovação, uma parada com motivo ou o fim do quadro), você a interrompeu, ou o processo morreu junto com o chat, o terminal ou a máquina. Em todos os casos, o estado está em `.koi/run/`, no commit junto com o código. É isso que permite à próxima execução continuar da última fase verificada, em qualquer sessão e com qualquer agente.

## Veja por que parou

O Koi não manda notificações. O motivo fica onde a execução estava:

- O `/junji goal` avisa no chat do agente: uma verificação vermelha, uma fase com aprovação, um subagente que falhou ou nenhuma fase restante.
- O cockpit do Yokai mostra `HALT` com o motivo, ou `STOPPED` depois que você apertou `x` ou o agente se desconectou.
- O `yokai` headless imprime `⚠ halt — <motivo>` e sai com código `2`. Com `--json`, a última linha do stdout traz também o [código de parada](/docs/yokai/cli#registro-de-resultado).

Para ver em que ponto está o quadro, cole isto em qualquer chat no repositório:

```text
Leia .koi/run/BOARD.json e .koi/run/NOTES.md. O que já foi verificado? O que vem depois? Espere antes de mudar qualquer código.
```

Uma boa resposta cita a última fase concluída e o resultado dela, o commit que ela gerou e o próximo cartão. Por exemplo: "P1 está concluída: adicionar, concluir e apagar funcionam, 14 testes passam, commit 3c9e1f2. A próxima é a P2, persistência. nextAction é /junji next."

Se a resposta não bater com o código, peça ao agente para rodar os comandos de `CONTEXT.md › Verification bar` e conferir o último commit antes de seguir.

## Deixe rodar de novo

Corrija o que o motivo aponta e comece a execução do mesmo jeito:

- No seu agente, envie `/junji goal` para as fases restantes rodarem sozinhas, ou `/junji next` para executar uma acompanhando de perto.
- No Yokai, aperte `r` no cockpit depois de uma parada pelo `x`, ou rode `yokai` de novo depois de um HALT ou de reiniciar a máquina. Uma fase com aprovação só roda quando você inicia com `--allow-gated`.

Se uma fase foi interrompida no meio, o cartão mostra `planning`, `building` ou `sealing`. As duas ferramentas continuam desse ponto e reaproveitam o plano da fase que já existe. Não existe flag `--resume`: rodar de novo é o que faz a execução continuar.

Se for trocar de agente, instale a skill Junji nele antes com `koi setup`, como em [Instalação](/docs/koi/install). O Yokai não precisa da skill.

## Quando todas as fases terminam

O `nextAction` vira `/junji consolidate`. Essa é a parada que sempre precisa de você. Teste a mudança primeiro. Use `/junji brief` para um resumo que você pode compartilhar ou `/junji consolidate` para encerrar a execução. Se faltar algo, `/junji iterate` acrescenta fases, e elas rodam como as outras.

## O que pode dar errado

- Não há quadro. Confira a branch e se você está na raiz do repositório. Uma execução terminada pode ter sido consolidada. Procure o documento que ela gravou, em geral em `specs/`.
- O agente diz que não vê `/junji`. A skill não está instalada para esse agente, ou o agente precisa ser reiniciado.
- Dois cartões estão em andamento. O `next` para e pede que você deixe só um. Decida qual fase está de fato em andamento e volte a outra para `todo`.
- A execução usa `BACKLOG.md` em vez de `BOARD.json`. É uma execução antiga, em Markdown. Peça ao agente para ler o `BACKLOG.md`. O Junji ainda aceita esse formato.

[Rodar sozinho](/docs/koi/autonomous) compara os dois jeitos de executar. [Trabalho entre sessões](/docs/architecture/sessions) explica o que cada arquivo guarda.

## Próximas cartas

- [![](/art/verbs/goal-card.webp) goal · Encadear fases](/docs/junji/goal)
- [![](/art/verbs/brief-card.webp) brief · Ver o que foi entregue](/docs/junji/brief)
