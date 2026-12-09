# goal

Deixe as fases rodarem sozinhas no chat do seu agente. O agente executa cada fase em um filho novo e para na fase que você indicar ou no primeiro problema.

## Quando usar

Use depois do `refine`, quando várias fases estiverem prontas e você confiar no plano. Você pode deixar rodando e cuidar de outra coisa. Quando precisa de você, ele para e diz o motivo. O agente precisa aceitar objetivos de longa duração e subagentes isolados. Se não aceitar, o `goal` avisa e não muda nada. Ele mesmo nunca muda o `nextAction`.

## Como funciona

1. O Junji passa um objetivo ao agente: executar as fases prontas, uma por vez.
2. Para cada fase, o agente inicia um filho novo com `/junji next --subagent`, espera o relato e relê o quadro.
3. Ele para na fase indicada em `--until` (inclusive), em uma verificação vermelha, em uma fase com aprovação ou quando não sobra fase pronta. Nunca tenta de novo e nunca roda `consolidate` nem `iterate`.

Opções:

- `--until P4` para depois da P4. `4` e `p4` também funcionam. `--until=p4` não.
- `--allow-gated` autoriza todas as fases com aprovação deste goal, respeitando as diretrizes permanentes.
- `--review` alterna: esgota as fases, roda `/junji review`, esgota as fases de correção que ele acrescenta e revisa de novo. Para na aprovação, em uma parada ou depois de três rodadas de revisão.

Ao contrário do Yokai, o `goal` não tem juiz separado, recuperação nem teto de custo, e o agente precisa ficar aberto enquanto ele roda. Cada filho roda o `next` normal. Para rodar em um terminal, num servidor ou no CI, veja [Execução autônoma](/docs/koi/autonomous).

## Exemplo

```text
/junji goal --until P4
```

Quando ele parar, leia o motivo no relatório. No fim do quadro, peça um `brief` e teste a mudança.

## O que pode dar errado

- O agente não tem ferramenta de objetivo ou de subagente. Use `next` várias vezes, ou o Yokai.
- Ele para em uma fase com aprovação. Esse é o padrão. Rode de novo com `--allow-gated` se aprovar.
- `--until` cita uma fase que não está no quadro. O goal não é criado.

## Próximas cartas

- [![](/art/verbs/brief-card.webp) brief · Experimentar a entrega](/docs/junji/brief)
- [![](/art/verbs/review-card.webp) review · Revisar a branch](/docs/junji/review)
