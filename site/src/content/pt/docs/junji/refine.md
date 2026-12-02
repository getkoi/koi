# refine

Divida o plano em fases que dá para implementar e verificar uma por vez. O Junji as grava como cartões em ordem no quadro.

## Quando usar

Rode depois do `plan`, quando o comportamento e as verificações estiverem claros. Rode de novo enquanto restarem fases, para dividir, juntar ou reordenar o trabalho não concluído. Depois que todas as fases terminarem, use o `iterate`.

## Como funciona

1. O Junji lê o `PLAN.md` e o `CONTEXT.md` e quebra o trabalho em fases que fazem sentido sozinhas e podem ser verificadas sozinhas, com as dependências primeiro.
2. Cada fase vira um cartão em `.koi/run/BOARD.json` com um `id` (`P0`, `P1`, ...), um `title`, `"status": "todo"` e uma `description` com o objetivo, os arquivos de origem e `depends_on` quando a dependência não for óbvia.
3. Fases irreversíveis, destrutivas ou que dependem de uma decisão humana recebem `"gated": true`.
4. Define o `nextAction` como `/junji next`.

Ao reorganizar, os cartões concluídos e as suas edições são preservados. Os IDs existentes não são renumerados em silêncio, porque as configurações por cartão do Yokai se referem a eles.

## Exemplo

```text
/junji refine
```

Para a correção da exportação, você poderia receber: P0, um teste que falha com 250 pedidos; P1, seguir o cursor de paginação; P2, com aprovação, trocar o job de exportação de produção para o código novo.

Abra o `BOARD.json` e leia o primeiro cartão. Ele deve dizer o que a fase entrega e como conferir.

## O que pode dar errado

- Uma fase é grande demais para ser verificada sozinha. Peça ao Junji para dividi-la.
- Um passo perigoso não tem aprovação. Peça `"gated": true` nele. Importar ou refinar um plano nunca aprova trabalho com aprovação.
- Tudo já está concluído. O `refine` indica o `iterate`.

## Próximas cartas

- [![](/art/verbs/next-card.webp) next · Executar uma fase](/docs/junji/next)
- [![](/art/verbs/goal-card.webp) goal · Executar várias fases](/docs/junji/goal)
