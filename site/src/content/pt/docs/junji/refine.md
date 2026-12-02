# refine

Um plano diz o que precisa mudar. O refine divide essa mudança em fases pequenas o bastante para que você possa testar cada uma por conta própria.

Use depois de [`plan`](/docs/junji/plan), quando o resultado esperado e as verificações estiverem claros. Se ainda houver uma regra ambígua, resolva com [`grill`](/docs/junji/grill) antes de organizar as fases.

## Exemplo de uso

Com o plano pronto, peça ao Junji que divida o trabalho em fases.

```text
/junji refine
```

Abra `.koi/run/BOARD.json` e leia o primeiro cartão. Ele deve dizer o que precisa ficar pronto nessa fase e como conferir o resultado. Se uma fase depender de outra, confira a ordem dos cartões.

Quando quiser começar a primeira fase, use [`next`](/docs/junji/next). Enquanto houver trabalho pendente, você pode voltar a `refine` para dividir ou reordenar as fases.

## Próximas cartas

- [![](/art/verbs/next-card.webp) next · Executar uma fase](/docs/junji/next)
- [![](/art/verbs/goal-card.webp) goal · Executar várias fases](/docs/junji/goal)
