Toda semana, a equipe financeira soma as vendas da semana anterior. Hoje, alguém copia os pedidos da loja para uma planilha, página por página. Quero delegar ao agente a mudança inteira: ao escolher uma semana, a pessoa deve conseguir baixar os pedidos e somar as vendas.

Antes de escrever código, combino com a equipe quais pedidos entram no arquivo e como vamos conferir a soma. Depois, deixo rodando. Fase por fase, o agente prepara a consulta, gera o arquivo e testa o botão de exportação, e cada fase é verificada antes de a próxima começar. Sou chamado quando há uma decisão a tomar e quando a exportação está pronta para eu tentar fechar a semana.

É assim que uso **Harvest Engineering**. Posso delegar uma entrega maior de uma vez porque deixei claros o objetivo, os limites e os testes. Os testes deixam o agente provar o próprio trabalho, então ele não precisa que eu mande seguir. Minha parte é decidir o que vale construir e verificar se resolveu o problema de quem vai usar.

<figure class="harvest-figure">
<figcaption>O ciclo de uma entrega</figcaption>
<div class="harvest-cycle">
<strong>Planejar com o agente</strong>
<span aria-hidden="true">↓</span>
<strong>As fases rodam sozinhas</strong>
<span aria-hidden="true">↓</span>
<strong>Experimentar a entrega</strong>
<small class="harvest-return"><b aria-hidden="true">↰</b> Se faltar algo, criar uma fase e deixar rodar</small>
<small>↓ Entrega aceita</small>
<strong>Consolidar</strong>
</div>
</figure>

## Preparar o terreno

![Um agricultor prepara o solo em terraços ao amanhecer.](/blog/harvest-engineering/01-fertile-soil.webp)

Antes de planejar a exportação, abro o projeto, faço um pedido de teste e descubro como rodar os testes existentes. Agora tenho um ponto de partida que outra pessoa ou outro agente consegue reproduzir. Em um projeto novo, às vezes preparar o terreno já é uma tarefa por si só.

## Entender o que importa

![Um agricultor confere o mapa do terreno à luz da lanterna.](/blog/harvest-engineering/02-walk-the-field.webp)

Antes de escrever o plano, pergunto a quem usa a planilha: “O que acontece quando os pedidos da semana ocupam duas páginas?” A resposta muda o que vamos testar.

<figure class="harvest-figure">
<figcaption>Quais pedidos entram no arquivo?</figcaption>
<ol class="harvest-path">
<li><strong>O filtro encontra</strong><span>Três pedidos da semana: A, B e C.</span></li>
<li><strong>A tela divide</strong><span>A e B na primeira página. C na segunda.</span></li>
<li><strong>O CSV reúne</strong><span>A, B e C no mesmo arquivo, independentemente da página aberta.</span></li>
</ol>
</figure>

Se a resposta já estiver documentada, sigo direto para o plano. Se a dúvida estiver no código, posso usar `/junji research` para descobrir, por exemplo, onde o sistema aplica o filtro de datas.

## Planejar em fases

![O Sentinela planta marcadores enquanto o agricultor confere a ordem das fileiras.](/blog/harvest-engineering/03-plant-the-seeds.webp)

Para este ciclo, combino com a equipe que vamos exportar em CSV todos os pedidos do período selecionado. Agendar o envio por e-mail fica para outra ocasião. Com esse limite claro, posso delegar a exportação inteira como uma tarefa. Cada fase leva junto o teste que prova que ela funciona, então o agente passa para a próxima sem esperar por mim.

Com o [Junji](/docs/junji), uso `begin` para levantar o que já existe, `plan` para escolher a abordagem e `refine` para dividir o trabalho. Para a exportação, o plano poderia ficar assim:

| Fase | Como saber que ficou pronta |
| --- | --- |
| P1. Buscar os pedidos do período | Com três pedidos dentro do intervalo e um fora, a consulta retorna exatamente os três esperados, mesmo com paginação. |
| P2. Gerar o CSV | Ao ler o arquivo gerado, um teste recupera os mesmos dados, inclusive um nome que contém vírgula. |
| P3. Ligar a exportação à tela | Com o filtro aplicado, clicar em exportar baixa um arquivo com os pedidos daquele período. |

É aqui que costumo economizar mais tempo. Se a primeira fase esquecer a paginação, ainda basta corrigir uma linha do plano. Mais tarde, o mesmo erro pode exigir mudanças na consulta, no arquivo e nos testes.

Nenhuma dessas fases pede aprovação. Nada na exportação é difícil de desfazer. Se uma fase rodasse uma migração em dados de produção, eu a marcaria para aprovação, e a execução pararia ali até eu autorizar.

## Deixar rodar

![Uma raposa observa as fileiras da plantação durante a noite.](/blog/harvest-engineering/04-let-it-grow.webp)

Quando aprovo o plano, entrego as fases. No chat do agente, é uma linha:

```text
/junji goal --until P3
```

O agente executa cada fase em um subagente novo e lê o quadro de novo antes de começar a próxima. Para uma execução mais longa, ou que não dependa do meu chat aberto, inicio o [Yokai](/docs/koi/autonomous) em um terminal, num servidor ou no CI:

```bash
yokai --headless --max-cost 10
```

O Yokai acrescenta um juiz que revisa cada mudança, uma recuperação para quando uma fase não passa nos testes e um teto para o que a execução pode gastar.

Nos dois casos, vou cuidar de outra coisa. Se o teste encontrar apenas os pedidos da primeira página, a fase continua aberta e o agente segue corrigindo a consulta. Isso não precisa de mim. Se eu quiser continuar mexendo no mesmo projeto, uso outra worktree para manter as alterações separadas.

<figure class="diagram" aria-labelledby="dg-loop-caption">
<figcaption id="dg-loop-caption">Quem está em cada etapa</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-loop-caption">
<svg viewBox="0 0 560 184" width="560" height="184" role="img" aria-labelledby="dg-loop-title dg-loop-desc">
<title id="dg-loop-title">O seu tempo e o tempo do Koi ao longo de um ciclo</title>
<desc id="dg-loop-desc">Uma linha do tempo de um ciclo em duas faixas, você e o Koi. Você e o Koi planejam juntos. Depois, o Koi executa as fases P1 a P3 sozinho enquanto você fica livre para outra coisa. Quando a entrega fica pronta, o Koi chama você e você a testa. Você encontra um problema, e o Koi executa a correção, P4, sozinho. Por fim, você e o Koi consolidam a execução juntos.</desc>
<defs><marker id="dg-loop-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<text class="dg-note is-start" x="72" y="16">tempo →</text>
<text class="dg-label is-start" x="0" y="56">Você</text>
<text class="dg-label is-start" x="0" y="120">Koi</text>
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

O Koi não me manda notificações. Quando precisa de mim, ele para e diz o motivo. Três coisas me trazem de volta:

- **Uma fase com aprovação.** A execução espera a minha autorização antes de começar essa fase.
- **Uma parada.** Um teste continua vermelho, ou a execução chega ao teto de custo. O `/junji goal` mostra o motivo no chat. O Yokai headless imprime o motivo e sai com código `2`, que eu ligo a uma notificação minha.
- **Uma entrega pronta para testar.** Não sobrou nenhuma fase, e o Koi indica `/junji consolidate`. Ele nunca executa esse passo sozinho.

## Conferir a entrega

![Um agricultor examina o arroz colhido antes de levá-lo ao armazém.](/blog/harvest-engineering/05-harvest.webp)

Desta vez, sou chamado porque a exportação está pronta. Peço um resumo com `/junji brief` e faço o que a equipe financeira faria: filtro uma semana, baixo o arquivo e abro a planilha que ela usa. Suponha que todos os testes passem, mas que os valores apareçam como texto. Os pedidos estão lá. Só que a pessoa ainda precisa corrigir a coluna inteira antes de somar as vendas.

Nenhum teste pegou isso, porque nenhum teste abriu o arquivo na planilha da equipe. Essa descoberta faz parte do mesmo ciclo, então descrevo uma nova fase:

```text
/junji iterate Ao abrir o CSV na planilha da equipe, os valores aparecem
como texto. Preciso conseguir somar a coluna de vendas sem convertê-la à mão.
```

Mando `/junji goal` de novo, e a correção roda sozinha, como as outras fases. Quando termina, abro o novo arquivo e tento a soma outra vez. Quando aceito o resultado, rodo `/junji consolidate` eu mesmo. Esse passo sempre precisa de uma pessoa. O Junji registra a entrega na documentação do projeto e encerra o trabalho atual.

## O que fica para o próximo ciclo

![Ao amanhecer, um agricultor conserta a irrigação para a próxima temporada.](/blog/harvest-engineering/06-care-for-the-field.webp)

No exemplo da planilha, vale guardar um pequeno arquivo de referência e registrar como a equipe importa os valores. Assim, na próxima exportação, já sabemos o que verificar. Em outro projeto, a melhoria pode ser um teste mais fiel ou uma instrução de instalação que faltou.

Reservo tempo para experimentar a entrega antes de começar o próximo ciclo. Uso os pesos abaixo para planejar um ciclo, com o meu tempo e o tempo da máquina lado a lado. A investigação só entra na conta quando uma dúvida pode mudar o plano.

<figure class="harvest-figure">
<figcaption>O seu tempo e o tempo da máquina por etapa</figcaption>
<dl class="harvest-budget harvest-split">
<dt>Investigar</dt>
<dd><b>Você</b><i class="effort-half effort-optional" aria-hidden="true"></i><span>0–½</span></dd>
<dd><b>Koi</b><i class="effort-one effort-optional is-machine" aria-hidden="true"></i><span>0–1</span></dd>
<dt>Planejar</dt>
<dd><b>Você</b><i class="effort-one" aria-hidden="true"></i><span>1</span></dd>
<dd><b>Koi</b><i class="effort-one is-machine" aria-hidden="true"></i><span>1</span></dd>
<dt>Executar as fases</dt>
<dd><b>Você</b><i class="effort-none" aria-hidden="true"></i><span>0</span></dd>
<dd><b>Koi</b><i class="effort-two is-machine" aria-hidden="true"></i><span>2</span></dd>
<dt>Testar e corrigir</dt>
<dd><b>Você</b><i class="effort-one" aria-hidden="true"></i><span>1</span></dd>
<dd><b>Koi</b><i class="effort-half is-machine" aria-hidden="true"></i><span>½</span></dd>
</dl>
</figure>

Preparar o ambiente e cuidar do projeto entre ciclos ficam fora dessa conta. Executar as fases ainda é a maior parte do ciclo, mas é tempo da máquina. A não ser que uma fase com aprovação ou uma parada me chame, nada disso é meu. As minhas partes vão para planejar e para experimentar a entrega, onde está a pergunta que os testes não respondem: a equipe consegue somar as vendas na planilha?

Para experimentar, escolha uma mudança pequena cujo resultado você consiga verificar pessoalmente. O [guia da primeira fase](/guia) ajuda a preparar esse primeiro ciclo e depois deixa o resto rodar sozinho.
