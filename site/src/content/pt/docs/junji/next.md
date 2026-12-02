# next

Cada chamada de next cuida de uma fase inteira: o agente lê o cartão, faz a mudança, roda as verificações e registra o resultado.

Use depois de [`refine`](/docs/junji/refine), com as fases no quadro e os comandos de teste em `CONTEXT.md`. O agente retoma primeiro a fase em andamento. Se nenhuma começou, pega a próxima disponível. Uma fase marcada para aprovação precisa da sua autorização.

## Exemplo de uso

Com as fases organizadas no quadro, peça ao Junji que execute a próxima.

```text
/junji next
```

O agente consulta o cartão, lê ou prepara o plano da fase e implementa a mudança. Depois, roda as verificações do projeto. Se alguma falhar, a fase continua aberta.

Confira o resultado no arquivo da fase e no commit. Use `next` de novo para continuar ou peça um [`brief`](/docs/junji/brief) para saber o que já dá para experimentar.

## Próximas cartas

- [![](/art/verbs/brief-card.webp) brief · Experimentar a entrega](/docs/junji/brief)
- [![](/art/verbs/review-card.webp) review · Revisar a branch](/docs/junji/review)
