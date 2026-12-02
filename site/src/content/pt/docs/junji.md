# Junji

O Junji é uma skill que ensina seu agente a conduzir uma mudança em fases. Você descreve o que quer entregar e pode conferir cada parte assim que ela fica pronta.

## Experimente no seu projeto

Instale a skill pelo terminal:

```sh
npx skills add getkoi/junji
```

Abra o agente na pasta do projeto e peça ao Junji que identifique as ferramentas e os testes.

```text
/junji begin
```

Com o levantamento pronto, descreva a mudança que você quer fazer.

```text
/junji plan Quero resolver [problema]. A mudança estará pronta quando [resultado esperado].
```

<figure class="harvest-figure">
<figcaption>Do plano à entrega</figcaption>
<ol class="harvest-path">
<li><strong>Dividir</strong><span>Com <a href="/docs/junji/refine"><code>refine</code></a>, o agente divide o plano em fases. Cada fase precisa de um resultado que você consiga verificar.</span></li>
<li><strong>Executar</strong><span><a href="/docs/junji/next"><code>next</code></a> executa uma fase, roda os testes e registra o resultado.</span></li>
<li><strong>Conferir</strong><span>Quando as fases terminarem, experimente a mudança. Se faltar algo, use <a href="/docs/junji/iterate"><code>iterate</code></a>.</span></li>
</ol>
</figure>

Se precisar trocar de chat ou de agente entre fases, abra o mesmo repositório com a skill instalada. O quadro indica de onde continuar.

[Abra o baralho](/docs/junji/guide) para escolher um verbo ou [experimente o prompt da primeira fase](/guia).

## Próximas cartas

- [![](/art/verbs/begin-card.webp) begin · Começar no repositório](/docs/junji/begin)
- [![](/art/verbs/plan-card.webp) plan · Descrever a mudança](/docs/junji/plan)
