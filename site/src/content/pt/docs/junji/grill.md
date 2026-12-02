# grill

Duas pessoas podem ler o mesmo requisito e construir coisas diferentes. O grill encontra essas lacunas enquanto a mudança ainda está no papel e grava cada resposta no disco.

## Quando usar

Use quando o plano parece frouxo, o escopo está vago ou os termos escorregam ("pedido" com dois sentidos diferentes). Ele precisa de um plano existente. Nunca muda o `nextAction`. O mesmo método roda dentro do `plan`, do `design` e do `iterate`.

## Como funciona

1. O Junji lê o plano, o `CONTEXT.md`, as notas de pesquisa e o `DESIGN.md`.
2. Pergunta de uma vez sobre todas as questões em aberto, numeradas e cada uma com a resposta recomendada. Uma rodada com mais de umas cinco perguntas põe primeiro as decisões que merecem um ADR.
3. Conforme as respostas se firmam, ele as registra: termos novos em `CONTEXT.md › Language`, justificativas em `PLAN.md › Key decisions`, fatos obrigatórios em `CONTEXT.md › Locked decisions`, escolhas visuais no `DESIGN.md`.

Nada que foi decidido fica só no chat.

## Exemplo

```text
/junji grill Leia o plano e me pergunte sobre tudo o que pode mudar a forma de implementar.
```

Uma pergunta típica: "3. Uma exportação de zero pedidos deve gerar um arquivo vazio ou uma linha de cabeçalho? Recomendado: linha de cabeçalho, para a planilha ainda mostrar as colunas."

## O que pode dar errado

- Respostas vagas ("o que você achar melhor") viram decisões registradas. Quando não fizer diferença para você, diga isso, e o Junji adota a recomendação dele.
- O grill não termina. Ele para quando nenhuma pergunta aberta pode mudar a implementação. Adie de forma explícita o que pode esperar.

## Próximas cartas

- [![](/art/verbs/design-card.webp) design · Definir uma interação](/docs/junji/design)
- [![](/art/verbs/refine-card.webp) refine · Organizar as fases](/docs/junji/refine)
