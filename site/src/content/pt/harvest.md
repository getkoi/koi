Há dois jeitos comuns de trabalhar com um agente de código. No primeiro, eu acompanho o chat e aprovo cada passo, e o agente só anda enquanto eu olho. No segundo, eu peço tudo de uma vez e descubro no fim o que ele entendeu.

Uso um terceiro, que tem o ritmo de uma lavoura. Chamo de **Harvest Engineering**: eu trabalho no começo e no fim, e o meio cresce sozinho.

## A ideia

- **Plantar.** Combino com o agente o objetivo, o limite e o teste de cada fase.
- **Deixar crescer.** O agente executa fase por fase, sem mim.
- **Colher.** Uso a entrega como quem vai usá-la e decido se ela resolve o problema.

<figure class="diagram" aria-labelledby="dg-loop-caption">
<figcaption id="dg-loop-caption">Quem está em cada etapa</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-loop-caption">
<svg viewBox="0 0 560 184" width="560" height="184" role="img" aria-labelledby="dg-loop-title dg-loop-desc">
<title id="dg-loop-title">O seu tempo e o tempo do agente ao longo de um ciclo</title>
<desc id="dg-loop-desc">Uma linha do tempo de um ciclo em duas faixas, você e o agente. Você e o agente planejam juntos. Depois, o agente executa as fases P1 a P3 sozinho enquanto você fica livre para outra coisa. Quando a entrega fica pronta, o agente chama você e você a testa. Você encontra um problema, e o agente executa a correção, P4, sozinho. Por fim, você e o agente consolidam a execução juntos.</desc>
<defs><marker id="dg-loop-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<text class="dg-note is-start" x="72" y="16">tempo →</text>
<text class="dg-label is-start" x="0" y="56">Você</text>
<text class="dg-label is-start" x="0" y="120">Agente</text>
<rect class="dg-box" x="72" y="32" width="72" height="48" rx="4"/>
<rect class="dg-box" x="72" y="96" width="72" height="48" rx="4"/>
<text class="dg-note" x="240" y="56">livre para outra coisa</text>
<rect class="dg-box" x="152" y="96" width="176" height="48" rx="4"/>
<text class="dg-note" x="240" y="120">P1 → P2 → P3</text>
<path class="dg-line" d="M332 120H368V84" marker-end="url(#dg-loop-head)"/>
<rect class="dg-box" x="336" y="32" width="64" height="48" rx="4"/>
<path class="dg-line" d="M404 56H440V92" marker-end="url(#dg-loop-head)"/>
<rect class="dg-box" x="408" y="96" width="64" height="48" rx="4"/>
<text class="dg-note" x="440" y="120">P4</text>
<rect class="dg-box" x="480" y="32" width="80" height="48" rx="4"/>
<rect class="dg-box" x="480" y="96" width="80" height="48" rx="4"/>
<text class="dg-note" x="108" y="168">planejar</text>
<text class="dg-note" x="240" y="168">fases rodam</text>
<text class="dg-note" x="368" y="168">testar</text>
<text class="dg-note" x="440" y="168">corrigir</text>
<text class="dg-note" x="520" y="168">consolidar</text>
</svg>
</div>
</figure>

O método não depende de uma ferramenta. Ele pede um agente que consiga rodar testes, e três combinados.

**A prova vem antes.** Cada fase sai do plano com o teste que diz quando ela terminou. O agente não precisa perguntar se acabou, porque o teste responde.

<figure class="diagram" aria-labelledby="dg-proof-caption">
<figcaption id="dg-proof-caption">Cada fase prova o próprio trabalho</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-proof-caption">
<svg viewBox="0 0 560 136" width="560" height="136" role="img" aria-labelledby="dg-proof-title dg-proof-desc">
<title id="dg-proof-title">Uma fase e o teste dela</title>
<desc id="dg-proof-desc">O agente executa uma fase e roda o teste combinado para ela. Se o teste passa, a fase fecha e a próxima começa. Se falha, a fase continua aberta e o agente corrige o trabalho.</desc>
<defs><marker id="dg-proof-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="128" height="48" rx="4"/>
<text class="dg-label" x="64" y="48">Fase</text>
<path class="dg-line" d="M132 48H212" marker-end="url(#dg-proof-head)"/>
<rect class="dg-box is-solid" x="216" y="24" width="128" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="48">Teste da fase</text>
<path class="dg-line" d="M348 48H428" marker-end="url(#dg-proof-head)"/>
<text class="dg-note" x="388" y="32">passou</text>
<rect class="dg-box" x="432" y="24" width="128" height="48" rx="4"/>
<text class="dg-label" x="496" y="48">Próxima fase</text>
<path class="dg-line is-dashed" d="M280 76V104H64V76" marker-end="url(#dg-proof-head)"/>
<text class="dg-note" x="172" y="120">falhou: o agente corrige</text>
</svg>
</div>
</figure>

**O agente chama por exceção.** Ele só me interrompe em três situações: uma fase difícil de desfazer precisa da minha aprovação, um teste continua vermelho depois das tentativas, ou a entrega está pronta.

**A colheita é minha.** Os testes provam o que foi combinado. O que ninguém combinou só aparece quando eu uso a entrega, e o que eu encontrar vira uma fase nova do mesmo ciclo.

## Um ciclo, passo a passo

O exemplo é uma troca que ninguém quer errar. A loja cobra os cartões por um provedor de pagamento antigo, e eu quero passar para um novo sem que o cliente perceba.

### 1. Preparar o terreno

![Um coelho de chapéu de palha usa uma enxada para preparar um arrozal em terraços. Estacas delimitam o canteiro.](/blog/harvest-engineering/01-fertile-soil.webp)

Antes de planejar, confirmo que o projeto funciona: abro a loja, faço uma compra no ambiente de teste e rodo os testes que já existem. Se o agente não consegue repetir esses três passos, ele não consegue provar nada depois.

### 2. Percorrer o campo

![À luz de uma lanterna de papel, um coelho estuda o mapa do terreno. Pequenas bandeiras de papel marcam as fileiras.](/blog/harvest-engineering/02-walk-the-field.webp)

Uma pergunta feita agora poupa uma correção depois. Pergunto a quem cuida do atendimento:

> O que acontece com o reembolso de uma compra feita no provedor antigo?

A resposta é que o cliente pode pedir reembolso por 90 dias, então o provedor antigo precisa continuar respondendo. Ela vira um teste: uma compra antiga é reembolsada no provedor antigo.

### 3. Plantar

![Uma lontra planta mudas de arroz em fileiras enquanto um coelho confere a ordem num pergaminho aberto.](/blog/harvest-engineering/03-plant-the-seeds.webp)

Primeiro, o limite. Neste ciclo, só os cartões mudam, e o provedor novo fica atrás de uma chave desligada. O Pix e o boleto ficam para outro ciclo.

Depois, as fases, cada uma com a própria prova:

| Fase | Como saber que ficou pronta |
| --- | --- |
| P1. Cobrar pelo provedor novo | No ambiente de teste, uma compra é aprovada, e um cartão recusado mostra o erro ao cliente. |
| P2. Receber a confirmação do pagamento | A mesma confirmação, entregue duas vezes, marca o pedido como pago uma vez só. |
| P3. Reembolsar | Uma compra nova é reembolsada no provedor novo, e uma compra antiga, no antigo. |

Este é o momento mais barato para errar. Se o plano esqueceu o reembolso das compras antigas, corrijo uma linha. Depois de tudo construído, o mesmo esquecimento só aparece quando um cliente fica sem o dinheiro de volta.

Nenhuma dessas fases pede aprovação, porque a chave desligada permite desfazer tudo. Apagar os dados do provedor antigo seria diferente: eu marcaria a fase, e a execução pararia ali até eu autorizar.

### 4. Deixar crescer

![À noite, uma raposa vigia as mudas de arroz. Ao fundo, um coelho escreve numa mesa baixa dentro de um pavilhão aberto.](/blog/harvest-engineering/04-let-it-grow.webp)

Entrego as fases e vou cuidar de outra coisa. Se a confirmação duplicada marcar o pedido como pago duas vezes, a fase continua aberta e o agente segue corrigindo, sem mim.

### 5. Colher

![Um coelho examina um feixe de arroz grão por grão, ao lado de uma pilha de feixes com etiquetas de papel.](/blog/harvest-engineering/05-harvest.webp)

As três fases fecharam. Ligo a chave no ambiente de teste e compro como um cliente compraria.

Todos os testes passaram, mas na fatura do cartão a cobrança aparece com a razão social da empresa, e não com o nome da loja. Um cliente que não reconhece a cobrança contesta a compra. Nenhum teste pegou isso, porque nenhum teste olhou a fatura.

Descrevo o problema como uma fase nova, o agente corrige sozinho e eu repito a compra. Quando o nome da loja aparece na fatura, aceito a entrega.

### 6. Cuidar do terreno

![Um coelho conserta uma comporta de irrigação com um malho de madeira. Um caderno aberto repousa sobre uma pedra.](/blog/harvest-engineering/06-care-for-the-field.webp)

Cada ciclo deixa o terreno melhor para o seguinte. Deste, guardo a lista de cartões de teste e uma nota sobre o nome na fatura. Quando chegar a vez do Pix, esse nome já entra no plano como teste.

## Como aplicar com o Koi

O [Koi](/docs) é a ferramenta que eu uso para esse ciclo, e ele tem duas partes. O [Junji](/docs/junji) guarda o plano e as fases em arquivos no repositório. O [Yokai](/docs/koi/autonomous) executa as fases sem supervisão, em um terminal, num servidor ou no CI.

<figure class="diagram" aria-labelledby="dg-apply-caption">
<figcaption id="dg-apply-caption">O ciclo com o Junji e o Yokai</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-apply-caption">
<svg viewBox="0 0 560 408" width="560" height="408" role="img" aria-labelledby="dg-apply-title dg-apply-desc">
<title id="dg-apply-title">As mensagens de um ciclo entre você, o Junji e o Yokai</title>
<desc id="dg-apply-desc">Você pede ao Junji begin, plan e refine, e o Junji devolve as fases, cada uma com o seu teste. Você inicia o Yokai, que executa as fases P1 a P3 sozinho e avisa quando a entrega está pronta. Você testa, descreve o que faltou com iterate e inicia o Yokai de novo. Quando a fase P4 fica pronta e você aceita o resultado, você roda consolidate no Junji.</desc>
<defs><marker id="dg-apply-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box is-solid" x="0" y="8" width="144" height="48" rx="4"/>
<text class="dg-label is-reverse" x="72" y="32">Você</text>
<rect class="dg-box" x="208" y="8" width="144" height="48" rx="4"/>
<text class="dg-label" x="280" y="32">Junji</text>
<rect class="dg-box" x="416" y="8" width="144" height="48" rx="4"/>
<text class="dg-label" x="488" y="32">Yokai</text>
<path class="dg-line" d="M72 60V400"/>
<path class="dg-line" d="M280 60V400"/>
<path class="dg-line" d="M488 60V400"/>
<text class="dg-note" x="176" y="84">begin, plan, refine</text>
<path class="dg-line" d="M76 96H276" marker-end="url(#dg-apply-head)"/>
<text class="dg-note" x="176" y="116">fases com teste</text>
<path class="dg-line is-dashed" d="M276 128H76" marker-end="url(#dg-apply-head)"/>
<text class="dg-note" x="384" y="148">yokai --headless</text>
<path class="dg-line" d="M76 160H484" marker-end="url(#dg-apply-head)"/>
<rect class="dg-box" x="440" y="176" width="96" height="48" rx="4"/>
<text class="dg-note" x="488" y="200">P1 → P3</text>
<text class="dg-note" x="384" y="244">entrega pronta</text>
<path class="dg-line is-dashed" d="M484 256H76" marker-end="url(#dg-apply-head)"/>
<text class="dg-note" x="176" y="276">iterate</text>
<path class="dg-line" d="M76 288H276" marker-end="url(#dg-apply-head)"/>
<text class="dg-note" x="384" y="308">yokai --headless</text>
<path class="dg-line" d="M76 320H484" marker-end="url(#dg-apply-head)"/>
<text class="dg-note" x="384" y="340">P4 pronta</text>
<path class="dg-line is-dashed" d="M484 352H76" marker-end="url(#dg-apply-head)"/>
<text class="dg-note" x="176" y="372">consolidate</text>
<path class="dg-line" d="M76 384H276" marker-end="url(#dg-apply-head)"/>
</svg>
</div>
</figure>

Cada passo do ciclo tem um comando:

| Passo | No Koi |
| --- | --- |
| Percorrer o campo | `/junji research`, para descobrir onde o código chama o provedor antigo |
| Plantar | `/junji begin`, `/junji plan` e `/junji refine` |
| Deixar crescer | `/junji goal --until P3` no chat, ou `yokai --headless --max-cost 10` fora dele |
| Colher | `/junji brief` para o resumo, `/junji iterate` para descrever o que faltou |
| Cuidar do terreno | `/junji consolidate` |

Os três combinados também estão lá:

- **A prova.** Cada fase do quadro leva o teste dela. No Yokai, um juiz ainda revisa cada mudança.
- **A exceção.** Uma fase marcada para aprovação faz a execução esperar. Quando para por um teste vermelho ou pelo teto de gasto, o Yokai headless sai com código `2`, que eu ligo a uma notificação.
- **A colheita.** O Koi nunca roda `/junji consolidate` sozinho. Esse passo registra a entrega na documentação do projeto e é sempre de uma pessoa.

Para começar, escolha uma mudança pequena, cujo resultado você consiga conferir pessoalmente. O [guia da primeira fase](/docs/koi/quickstart) prepara esse primeiro ciclo e deixa o resto rodar sozinho.
