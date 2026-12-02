# iterate

Experimentar a mudança pronta às vezes revela mais uma coisa que vale fazer. O iterate a acrescenta à mesma execução como fases novas, já planejadas.

## Quando usar

Use depois que todas as fases terminaram e antes do `consolidate`. Se ainda há fases pendentes, use o `refine`. Você precisa dizer o que quer mudar.

## Como funciona

1. O Junji lê o plano, o quadro, as notas, as pesquisas e o `DESIGN.md`, e passa os olhos no código que o pedido toca.
2. Forma uma opinião e faz perguntas sobre a diferença, inclusive sobre como dividi-la em fases.
3. Registra termos e decisões novos no `CONTEXT.md` e no `PLAN.md`, e decisões visuais no `DESIGN.md`.
4. Acrescenta cartões a partir do próximo ID livre (`P5` depois de `P4`) e grava um plano de fase completo para cada um, para que o `next` ou o Yokai possam executá-los direto.
5. Volta o `nextAction` de `/junji consolidate` para `/junji next`.

Os resultados anteriores ficam como estão. Ele não escreve código de produto.

## Exemplo

```text
/junji iterate As exportações devem incluir o e-mail do cliente. Pronto quando o CSV tiver uma coluna de e-mail preenchida em todos os pedidos.
```

Se você usa o Yokai, abra o `yokai setup` depois, para as fases novas receberem um tier revisado e para uma barra alterada ser revisada.

## O que pode dar errado

- Uma fase ainda está em `todo` ou em andamento. Termine-a, ou use o `refine`.
- Você não fez um pedido. O Junji pede um e para.

## Próximas cartas

- [![](/art/verbs/next-card.webp) next · Executar uma fase](/docs/junji/next)
- [![](/art/verbs/review-card.webp) review · Revisar a branch](/docs/junji/review)
