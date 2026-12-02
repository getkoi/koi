# brief

Receba um resumo em linguagem simples do que já funciona, de como experimentar e do que observar. O Junji lê as fases concluídas e responde no chat. Ele não grava nada.

## Quando usar

Use quando você ou alguém da equipe quer experimentar o trabalho: depois de um `next`, quando um `goal` termina, antes de uma demonstração. Pelo menos uma fase precisa estar concluída. Ele nunca muda o `nextAction`.

## Como funciona

1. O Junji lê o quadro, as seções Outcome e "Explicitly out" de cada fase concluída e os comandos do `CONTEXT.md`. Ele não lê o plano nem inventa comandos a partir do código.
2. Responde em três blocos curtos: Shipped (o que o produto faz agora), Use and check (os comandos para rodar e testar) e Watch (o que ainda não existe ou precisa de um olhar humano).

A primeira linha traz a contagem e a próxima ação, por exemplo `2 of 4 landed. Next action: /junji next`.

## Exemplo

```text
/junji brief
```

## O que pode dar errado

- `0 of M landed`. Nada está concluído ainda, então não há o que resumir.
- O resumo cita um comando que não funciona. Ele vem do `CONTEXT.md`. Corrija lá.

## Próximas cartas

- [![](/art/verbs/next-card.webp) next · Executar uma fase](/docs/junji/next)
- [![](/art/verbs/review-card.webp) review · Revisar a branch](/docs/junji/review)
