# review

Depois que o código entra na branch, o review compara a mudança completa com o plano e procura problemas que os testes talvez tenham deixado passar.

Use depois de [`next`](/docs/junji/next) ou [`goal`](/docs/junji/goal), quando as mudanças já estiverem registradas no Git, nenhuma fase estiver em andamento e o diretório de trabalho estiver limpo. Ainda pode haver fases que ninguém começou.

## Exemplo de uso

Com as mudanças registradas no Git, peça uma revisão da branch.

```text
/junji review
```

Confira a base de comparação indicada pelo Junji. Para escolher outra, use `--base` com o nome da branch de base. O parecer fica em `.koi/run/reviews/`.

Problemas críticos e correções obrigatórias viram fases para [`next`](/docs/junji/next). Se todas as fases estiverem concluídas e você já tiver aceitado a entrega, siga para [`consolidate`](/docs/junji/consolidate).

## Próximas cartas

- [![](/art/verbs/next-card.webp) next · Executar uma fase](/docs/junji/next)
- [![](/art/verbs/consolidate-card.webp) consolidate · Encerrar o trabalho](/docs/junji/consolidate)
