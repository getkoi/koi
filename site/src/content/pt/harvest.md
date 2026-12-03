Toda semana, a equipe financeira soma as vendas da semana anterior. Hoje, alguém copia os pedidos da loja para uma planilha, página por página.

Quero entregar essa mudança inteira a um agente: a pessoa escolhe uma semana, baixa os pedidos e soma as vendas. E não quero ficar olhando o chat enquanto ele trabalha.

O jeito que encontrei tem o ritmo de uma lavoura. Chamo de **Harvest Engineering**:

- **Eu preparo e planto.** Combino com a equipe o objetivo, os limites e os testes.
- **A lavoura cresce sozinha.** O agente executa fase por fase, e cada fase prova o próprio trabalho antes da seguinte.
- **Eu colho.** Experimento a entrega e descubro se ela resolve o problema de quem vai usar.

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

Dá para delegar tanto de uma vez porque os testes foram combinados antes. O agente não precisa que eu mande seguir.

## Preparar o terreno

![Um coelho de chapéu de palha usa uma enxada para preparar um arrozal em terraços. Estacas delimitam o canteiro.](/blog/harvest-engineering/01-fertile-soil.webp)

Antes de planejar, deixo o projeto em um estado que outra pessoa ou outro agente consegue reproduzir:

1. Abro o projeto.
2. Faço um pedido de teste.
3. Descubro como rodar os testes que já existem.

Em um projeto novo, só isso já pode ser uma tarefa.

## Entender o que importa

![À luz de uma lanterna de papel, um coelho estuda o mapa do terreno. Pequenas bandeiras de papel marcam as fileiras.](/blog/harvest-engineering/02-walk-the-field.webp)

Uma boa pergunta antes do plano poupa uma correção depois. Pergunto a quem usa a planilha:

> O que acontece quando os pedidos da semana ocupam duas páginas?

A resposta muda o que vamos testar.

<figure class="harvest-figure">
<figcaption>Quais pedidos entram no arquivo?</figcaption>
<ol class="harvest-path">
<li><strong>O filtro encontra</strong><span>Três pedidos da semana: A, B e C.</span></li>
<li><strong>A tela divide</strong><span>A e B na primeira página. C na segunda.</span></li>
<li><strong>O CSV reúne</strong><span>A, B e C no mesmo arquivo, independentemente da página aberta.</span></li>
</ol>
</figure>

Nem sempre preciso perguntar:

- Se a resposta já está documentada, sigo direto para o plano.
- Se a dúvida está no código, uso `/junji research`. Por exemplo, para descobrir onde o sistema aplica o filtro de datas.

## Planejar em fases

![Uma lontra planta mudas de arroz em fileiras enquanto um coelho confere a ordem num pergaminho aberto.](/blog/harvest-engineering/03-plant-the-seeds.webp)

Primeiro, o limite. Neste ciclo, vamos exportar em CSV todos os pedidos do período selecionado. Agendar o envio por e-mail fica para outra vez.

Depois, as fases. Com o [Junji](/docs/junji), são três comandos:

- `begin` levanta o que já existe.
- `plan` escolhe a abordagem.
- `refine` divide o trabalho em fases.

Cada fase leva junto o teste que prova que ela funciona:

| Fase | Como saber que ficou pronta |
| --- | --- |
| P1. Buscar os pedidos do período | Com três pedidos dentro do intervalo e um fora, a consulta retorna exatamente os três esperados, mesmo com paginação. |
| P2. Gerar o CSV | Ao ler o arquivo gerado, um teste recupera os mesmos dados, inclusive um nome que contém vírgula. |
| P3. Ligar a exportação à tela | Com o filtro aplicado, clicar em exportar baixa um arquivo com os pedidos daquele período. |

É aqui que mais economizo tempo. Se eu notar agora que o plano esqueceu a paginação, corrijo uma linha. Com tudo construído, o mesmo erro custa mudanças na consulta, no arquivo e nos testes.

Nenhuma dessas fases pede aprovação, porque nada na exportação é difícil de desfazer. Uma migração em dados de produção seria diferente: eu marcaria a fase para aprovação, e a execução pararia ali até eu autorizar.

## Deixar rodar

![À noite, uma raposa vigia as mudas de arroz. Ao fundo, um coelho escreve numa mesa baixa dentro de um pavilhão aberto.](/blog/harvest-engineering/04-let-it-grow.webp)

Com o plano aprovado, entrego as fases. Há dois jeitos.

**No chat do agente**, é uma linha:

```text
/junji goal --until P3
```

O agente executa cada fase em um subagente novo e relê o quadro antes de começar a próxima.

**Fora do chat**, para execuções longas, inicio o [Yokai](/docs/koi/autonomous) em um terminal, num servidor ou no CI:

```bash
yokai --headless --max-cost 10
```

O Yokai acrescenta três coisas:

- um juiz que revisa cada mudança;
- uma recuperação para quando uma fase não passa nos testes;
- um teto para o que a execução pode gastar.

Nos dois casos, vou cuidar de outra coisa. Se o teste só encontrar os pedidos da primeira página, a fase continua aberta e o agente segue corrigindo a consulta, sem mim. Se eu quiser mexer no mesmo projeto enquanto isso, uso outra worktree.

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

## Colher e conferir

![Um coelho examina um feixe de arroz grão por grão, ao lado de uma pilha de feixes com etiquetas de papel.](/blog/harvest-engineering/05-harvest.webp)

Desta vez, sou chamado porque a exportação está pronta. Faço o que a equipe financeira faria:

1. Peço um resumo com `/junji brief`.
2. Filtro uma semana e baixo o arquivo.
3. Abro o arquivo na planilha que a equipe usa.

Suponha que todos os testes passaram, mas os valores aparecem como texto. Os pedidos estão lá, só que alguém ainda precisa converter a coluna inteira antes de somar.

Nenhum teste pegou isso, porque nenhum teste abriu o arquivo na planilha da equipe. A descoberta faz parte do mesmo ciclo, então descrevo uma nova fase:

```text
/junji iterate Ao abrir o CSV na planilha da equipe, os valores aparecem
como texto. Preciso conseguir somar a coluna de vendas sem convertê-la à mão.
```

Daí em diante:

1. Mando `/junji goal` de novo, e a correção roda sozinha, como as outras fases.
2. Abro o novo arquivo e tento a soma outra vez.
3. Quando aceito o resultado, rodo `/junji consolidate` eu mesmo.

Esse último passo sempre precisa de uma pessoa. O Junji registra a entrega na documentação do projeto e encerra o trabalho atual.

## O que fica para o próximo ciclo

![Um coelho conserta uma comporta de irrigação com um malho de madeira. Um caderno aberto repousa sobre uma pedra.](/blog/harvest-engineering/06-care-for-the-field.webp)

Todo ciclo deixa algo para o seguinte. Neste, vale guardar:

- um pequeno arquivo de referência;
- uma nota sobre como a equipe importa os valores.

Na próxima exportação, já sabemos o que verificar. Em outro projeto, a melhoria pode ser um teste mais fiel ou uma instrução de instalação que faltava.

Para planejar um ciclo, ponho o meu tempo e o tempo da máquina lado a lado:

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

Como ler essa conta:

- **Executar as fases** é a maior parte do ciclo, mas é tempo da máquina. Só entro se uma fase com aprovação ou uma parada me chamar.
- **Planejar e experimentar** são as minhas partes. É onde está a pergunta que os testes não respondem: a equipe consegue somar as vendas na planilha?
- **Investigar** só entra quando uma dúvida pode mudar o plano.
- **Preparar o ambiente** e cuidar do projeto entre ciclos ficam fora da conta.

Para começar, escolha uma mudança pequena cujo resultado você consiga conferir pessoalmente. O [guia da primeira fase](/guia) prepara esse primeiro ciclo e depois deixa o resto rodar sozinho.
