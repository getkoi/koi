# consolidate

Quando você aceita a entrega, o Junji reúne o que vale a pena guardar na documentação do projeto e encerra o trabalho.

Use depois que todas as fases de [`next`](/docs/junji/next) ou [`goal`](/docs/junji/goal) terminarem. Se fez uma revisão, resolva as correções obrigatórias primeiro. Se ainda quiser mudar o comportamento, use [`iterate`](/docs/junji/iterate) enquanto o quadro está aberto.

## Exemplo de uso

Com todas as fases concluídas e a entrega aceita, peça ao Junji que prepare a documentação final.

```text
/junji consolidate
```

Leia o documento antes de confirmar. Ele deve explicar o que mudou e como verificar a entrega.

Com a sua confirmação, o Junji salva a documentação e remove `.koi/run/` no mesmo commit. As fases ficam no histórico do Git. As configurações e os sensores reutilizáveis continuam em `.koi/`. Para começar outro trabalho, volte a [`begin`](/docs/junji/begin).

## Próximas cartas

- [![](/art/verbs/iterate-card.webp) iterate · Ampliar o trabalho](/docs/junji/iterate)
- [![](/art/verbs/begin-card.webp) begin · Conhecer o projeto](/docs/junji/begin)
