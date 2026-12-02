# goal

Se várias fases já estão prontas para começar, você pode pedir ao agente que as execute em sequência e pare em um ponto escolhido por você.

Use depois de [`refine`](/docs/junji/refine). Seu agente precisa oferecer objetivos de longa duração e conseguir abrir subagentes. Cada subagente roda uma fase com [`next`](/docs/junji/next). O agente principal espera o relatório e consulta o quadro antes de iniciar a seguinte.

## Exemplo de uso

Escolha no quadro a última fase que quer executar agora. No comando abaixo, substitua o trecho entre colchetes pelo identificador desse cartão.

```text
/junji goal --until [ID da fase]
```

A execução inclui a fase indicada. Se um teste falhar ou faltar uma autorização, o agente para antes. Depois, peça um [`brief`](/docs/junji/brief) para conferir a entrega.

A opção `--review` inclui até três rodadas de revisão. Use `--allow-gated` apenas se quiser autorizar as fases marcadas nessa execução.

## Próximas cartas

- [![](/art/verbs/brief-card.webp) brief · Experimentar a entrega](/docs/junji/brief)
- [![](/art/verbs/review-card.webp) review · Revisar a branch](/docs/junji/review)
