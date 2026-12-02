# Retomar o trabalho

Abra um chat novo, ou outro agente, no mesmo repositório e continue a partir da última fase verificada.

Tudo o que a próxima sessão precisa está em `.koi/run/`. Abra o repositório no agente que você quer usar. Se for um agente diferente da última vez, instale a skill Junji nele primeiro com `npx skills add getkoi/koi --skill junji`.

## Descubra o próximo passo

Cole isto no chat novo:

```text
Leia .koi/run/BOARD.json e .koi/run/NOTES.md. O que já foi verificado? O que vem depois? Espere antes de mudar qualquer código.
```

Uma boa resposta cita a última fase concluída e o resultado dela, o commit que ela gerou e o próximo cartão. Por exemplo: "P1 está concluída: adicionar, concluir e apagar funcionam, 14 testes passam, commit 3c9e1f2. A próxima é a P2, persistência. nextAction é /junji next."

Se a resposta não bater com o código, peça ao agente para rodar os comandos de `CONTEXT.md › Verification bar` e conferir o último commit antes de seguir.

## Continue

Rode `/junji next`. O agente pega a fase em andamento, ou o primeiro cartão `todo`, e a executa.

Se uma fase foi interrompida no meio, o cartão mostra `planning`, `building` ou `sealing`. O `next` retoma desse ponto e reaproveita o plano da fase que já existe.

Se todas as fases estão concluídas, `nextAction` é `/junji consolidate`. Teste a mudança primeiro. Use `/junji brief` para um resumo que você pode compartilhar, `/junji iterate` para acrescentar trabalho ou `/junji consolidate` para encerrar a execução.

Para retomar uma execução sem supervisão, rode `yokai` no repositório. Ele lê o mesmo status dos cartões.

## O que pode dar errado

- Não há quadro. Confira a branch e se você está na raiz do repositório. Uma execução terminada pode ter sido consolidada. Procure o documento que ela gravou, em geral em `specs/`.
- O agente diz que não vê `/junji`. A skill não está instalada para esse agente, ou o agente precisa ser reiniciado.
- Dois cartões estão em andamento. O `next` para e pede que você deixe só um. Decida qual fase está de fato em andamento e volte a outra para `todo`.
- A execução usa `BACKLOG.md` em vez de `BOARD.json`. É uma execução antiga, em Markdown. Peça ao agente para ler o `BACKLOG.md`. O Junji ainda aceita esse formato.

[Trabalho entre sessões](/docs/architecture/sessions) explica o que cada arquivo guarda.

## Próximas cartas

- [![](/art/verbs/brief-card.webp) brief · Ver o que foi entregue](/docs/junji/brief)
- [![](/art/verbs/next-card.webp) next · Retomar uma fase](/docs/junji/next)
