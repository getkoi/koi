# Retomar o trabalho

Abra o mesmo repositório no agente que você quer usar. O Junji deixou ali o plano, o resultado da última fase e o próximo passo. Se mudou de agente, confira se ele também tem a skill Junji instalada.

## Encontre o próximo passo

Cole esta mensagem no novo chat:

```text
Leia .koi/run/BOARD.json e .koi/run/NOTES.md. O que já foi verificado? Qual é o próximo passo? Aguarde antes de alterar o código.
```

Digamos que a primeira sessão adicionou um teste para uma rota da sua API. Confira se a resposta aponta esse teste, o commit correspondente e a fase que ficou pendente. Se o quadro divergir do código, peça ao agente que confira o diff e rode o teste antes de continuar.

## Continue a fase

Quando o próximo passo fizer sentido, rode `/junji next`. O agente pega a próxima fase do quadro. Se não houver trabalho pendente, confira a entrega antes de autorizar `/junji consolidate`.

Se o agente não encontrar o quadro, confira o diretório e a branch. Uma execução concluída pode já ter sido consolidada. Veja [os arquivos do projeto](/docs/architecture/files) para entender o que permanece.

## Próximas cartas

- [![](/art/verbs/brief-card.webp) brief · Conferir o que já funciona](/docs/junji/brief)
- [![](/art/verbs/next-card.webp) next · Retomar uma fase](/docs/junji/next)
