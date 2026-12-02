# plan

Descreva a mudança e o que significa estar pronta. O Junji raciocina sobre ela, faz perguntas até nada importante ficar em aberto e grava o plano e a barra de verificação.

## Quando usar

Rode depois do `begin`. É aqui que as decisões que sustentam o trabalho são tomadas, então ele leva mais tempo que os outros verbos. Traga o ticket, a RFC ou uma descrição simples.

## Como funciona

1. O Junji lê a sua fonte, passa os olhos no código que a mudança toca e lê as notas de pesquisa e o `DESIGN.md`, se existirem.
2. Se o trabalho tem interface e não existe `DESIGN.md`, ele roda o `design` primeiro.
3. Forma a própria opinião e depois faz perguntas a você: cada questão aberta que pode mudar a implementação, numerada e com uma resposta recomendada.
4. Grava `.koi/run/PLAN.md`: o problema, a abordagem e cada decisão importante com o motivo.
5. Preenche o `CONTEXT.md`: decisões travadas, diretrizes permanentes como a política de branch e de push, o formato da entrega e a barra de verificação, com os comandos exatos que toda fase precisa passar.

Com `--html` e a skill html-artifact instalada (`npx skills add getkoi/html-artifact --skill html-artifact`), o plano vira um único `PLAN.html` offline que você lê ao lado do agente. Os verbos seguintes editam esse mesmo arquivo. Uma execução tem um plano, em um formato.

## Exemplo

```text
/junji plan A exportação de pedidos perde todas as páginas depois da primeira. Corrija para que a exportação CSV tenha todos os pedidos. Pronto quando uma exportação de 250 pedidos tiver 250 linhas.
```

Leia o `PLAN.md` para ver a abordagem e `CONTEXT.md › Verification bar` para ver os comandos. Se falta na barra uma verificação que importa para você, diga agora.

## O que pode dar errado

- A barra cita um comando que ainda não existe. Tudo bem se a primeira fase o criar, como fase de bootstrap. Nenhuma fase passa enquanto ele não existir.
- O plano parece raso. Rode `grill` para mais uma rodada.
- `PLAN.md` e `CONTEXT.md` discordam. Na execução vale o `CONTEXT.md`. Corrija o que estiver errado.

## Próximas cartas

- [![](/art/verbs/grill-card.webp) grill · Esclarecer um requisito](/docs/junji/grill)
- [![](/art/verbs/refine-card.webp) refine · Organizar as fases](/docs/junji/refine)
