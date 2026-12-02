# review

Compare a branch inteira com o plano e procure problemas que os testes não pegaram. As correções obrigatórias viram fases comuns para o next.

## Quando usar

Use depois do `next` ou do `goal`, com o trabalho em commit. A árvore precisa estar limpa e nenhuma fase pode estar em andamento. Fases não iniciadas podem continuar no quadro. O Junji avisa e revisa o que está na branch.

## Como funciona

1. O Junji descobre a branch base, ou usa `--base <ref>`.
2. Lê o diff contra a base, o `CONTEXT.md`, o plano e o quadro, e investiga o código onde algo parece errado.
3. Grava uma nota em `.koi/run/reviews/review-NN.md`, com cada achado ligado a um arquivo e uma linha e classificado como Critical, Required, Nit, Optional ou FYI.
4. Achados Critical e Required viram cartões `todo` novos, com planos de fase próprios. O veredito é Approve ou Request changes. Só Request changes define o `nextAction` como `/junji next`.

Ele não escreve código de produto. `--subagent` roda a revisão em um filho isolado.

Isso não é o juiz do Yokai. O juiz revisa o diff de uma iteração dentro de uma fase. O `review` lê um pull request inteiro e agenda fases.

## Exemplo

```text
/junji review --base main
```

Leia a nota e rode `next` para as fases de correção.

## O que pode dar errado

- A árvore está suja. O Junji lista os caminhos e para. Faça o commit ou descarte você mesmo.
- Há uma fase em andamento. Termine-a com `next` primeiro.
- A base usada foi a errada. Passe `--base` explicitamente.

## Próximas cartas

- [![](/art/verbs/next-card.webp) next · Executar uma fase](/docs/junji/next)
- [![](/art/verbs/consolidate-card.webp) consolidate · Encerrar a execução](/docs/junji/consolidate)
