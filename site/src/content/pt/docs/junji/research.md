# research

Responda a uma pergunta factual com fontes primárias antes de planejar. O Junji grava uma nota com fontes para cada pergunta e não mexe no plano nem no quadro.

## Quando usar

Use quando o plano depende de um fato de que você não tem certeza: como uma API pagina, o que uma versão de biblioteca aceita, o que o código atual realmente faz. Rode a qualquer momento depois do `begin`, quantas vezes quiser. Ele nunca muda o `nextAction`. O `plan` e o `grill` também o chamam sozinhos quando esbarram em uma lacuna factual.

## Como funciona

1. O Junji tira as perguntas da sua mensagem. Se você só aponta um documento, ele propõe uma lista curta de lacunas factuais e pergunta antes de pesquisar.
2. Pesquisa só em fontes primárias: documentação oficial, código-fonte, especificações, APIs do próprio fornecedor. Não usa posts de blog sobre elas.
3. Grava uma nota por pergunta em `.koi/run/researches/NN-<slug>.md`, com as afirmações e as fontes.

As notas são contexto, não decisões. O `plan` e o `grill` leem todas as notas antes de raciocinar.

## Exemplo

```text
/junji research A API de pedidos devolve um cursor ou um número de página, e qual é o tamanho máximo da página?
```

Confira as fontes da nota e continue o planejamento.

## O que pode dar errado

- Você fez uma pergunta que na verdade é uma decisão ("devemos usar cursores?"). O research responde fatos. Leve decisões para o `plan` ou o `grill`.
- Ainda não existe `.koi/run/`. Rode o `begin` primeiro. O `research` não cria a pasta de trabalho.

## Próximas cartas

- [![](/art/verbs/plan-card.webp) plan · Escrever o plano](/docs/junji/plan)
- [![](/art/verbs/design-card.webp) design · Definir uma interação](/docs/junji/design)
