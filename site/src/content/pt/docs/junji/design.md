# design

Quando o trabalho muda uma tela, vale combinar o que a pessoa vai ver e o que acontece quando ela interage. O Junji registra esse comportamento para quem for implementar.

Use depois de [`begin`](/docs/junji/begin), antes de implementar a interface. Você pode chegar aqui direto ou durante [`plan`](/docs/junji/plan), se perceber que o comportamento ainda está em aberto. Traga o guia visual do projeto ou uma tela que sirva de referência.

## Exemplo de uso

Descreva a tarefa de quem vai usar a interface. Se houver uma referência visual ou um guia do projeto, inclua no pedido.

```text
/junji design Quero definir como a pessoa vai [tarefa]. O que ela precisa ver em cada etapa?
```

Converse com o Junji sobre as ações disponíveis e o que acontece depois de cada uma. O que vocês combinarem fica em `.koi/run/DESIGN.md`. Volte a [`plan`](/docs/junji/plan) para definir como verificar a implementação.

## Próximas cartas

- [![](/art/verbs/plan-card.webp) plan · Preparar o plano](/docs/junji/plan)
- [![](/art/verbs/grill-card.webp) grill · Esclarecer um requisito](/docs/junji/grill)
