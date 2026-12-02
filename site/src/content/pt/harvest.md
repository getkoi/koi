Na segunda-feira, a equipe financeira precisa somar as vendas da semana anterior. Hoje, alguém copia os pedidos da loja para uma planilha, página por página. Quero delegar ao agente a mudança inteira: ao escolher uma semana, a pessoa deve conseguir baixar os pedidos e somar as vendas.

Antes de escrever código, combino com a equipe quais pedidos entram no arquivo e como vamos conferir a soma. Com isso definido, o agente pode preparar a consulta, gerar o arquivo e testar o botão de exportação. Eu volto para abrir a planilha e tentar fazer o fechamento da semana.

É assim que uso **Harvest Engineering**. Posso delegar uma entrega maior de uma vez porque deixei claros o objetivo, os limites e os testes. As fases dão ao agente uma maneira de conferir o próprio trabalho. Minha parte é decidir o que vale construir e verificar se resolveu o problema de quem vai usar.

<figure class="harvest-figure">
<figcaption>O ciclo de uma entrega</figcaption>
<div class="harvest-cycle">
<strong>Planejar</strong>
<span aria-hidden="true">↓</span>
<strong>Implementar e testar</strong>
<span aria-hidden="true">↓</span>
<strong>Experimentar a entrega</strong>
<small class="harvest-return"><b aria-hidden="true">↰</b> Se faltar algo, voltar à execução</small>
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

Para este ciclo, combino com a equipe que vamos exportar em CSV todos os pedidos do período selecionado. Agendar o envio por e-mail fica para outra ocasião. Com esse limite claro, posso delegar a exportação inteira como uma tarefa. As fases servem para o agente verificar o progresso sem que eu precise voltar ao chat para encomendar a próxima parte.

Com o [Junji](/docs/junji), uso `begin` para levantar o que já existe, `plan` para escolher a abordagem e `refine` para dividir o trabalho. Para a exportação, o plano poderia ficar assim:

| Fase | Como saber que ficou pronta |
| --- | --- |
| Buscar os pedidos do período | Com três pedidos dentro do intervalo e um fora, a consulta retorna exatamente os três esperados, mesmo com paginação. |
| Gerar o CSV | Ao ler o arquivo gerado, um teste recupera os mesmos dados, inclusive um nome que contém vírgula. |
| Ligar a exportação à tela | Com o filtro aplicado, clicar em exportar baixa um arquivo com os pedidos daquele período. |

É aqui que costumo economizar mais tempo. Se a primeira fase esquecer a paginação, ainda basta corrigir uma linha do plano. Mais tarde, o mesmo erro pode exigir mudanças na consulta, no arquivo e nos testes.

## Deixar o agente trabalhar

![Uma raposa observa as fileiras da plantação durante a noite.](/blog/harvest-engineering/04-let-it-grow.webp)

Posso acompanhar uma fase por vez com `/junji next` ou entregar o plano preparado ao [Yokai](/docs/yokai/run). O agente implementa e executa as verificações. Se o teste encontrar apenas os pedidos da primeira página, a fase ainda está aberta. Posso me dedicar a outro trabalho enquanto o agente corrige a consulta. Se precisar mexer no mesmo projeto, uso outra worktree para manter as alterações separadas.

<figure class="harvest-figure">
<figcaption>Como outra sessão retoma a exportação</figcaption>
<ol class="harvest-path">
<li><strong>Sexta-feira</strong><span>O agente termina a consulta e verifica os três pedidos.</span></li>
<li><strong>No repositório</strong><span>Em <code>.koi/run/</code>, o arquivo da fase registra o resultado e o quadro indica a próxima tarefa.</span></li>
<li><strong>Segunda-feira</strong><span>Outro agente lê esses registros e começa a gerar o CSV.</span></li>
</ol>
</figure>

## Conferir a entrega

![Um agricultor examina o arroz colhido antes de levá-lo ao armazém.](/blog/harvest-engineering/05-harvest.webp)

Peço um resumo com `/junji brief` e faço o que a equipe financeira faria: filtro uma semana, baixo o arquivo e abro a planilha que ela usa. Suponha que todos os testes passem, mas que os valores apareçam como texto. Os pedidos estão lá. Só que a pessoa ainda precisa corrigir a coluna inteira antes de somar as vendas.

Essa descoberta faz parte do mesmo ciclo. Com o plano original concluído, peço uma nova fase:

```text
/junji iterate Ao abrir o CSV na planilha da equipe, os valores aparecem
como texto. Preciso conseguir somar a coluna de vendas sem convertê-la à mão.
```

Abro o novo arquivo e tento a soma novamente. Quando aceito o resultado, autorizo `/junji consolidate`. O Junji registra a entrega na documentação do projeto e encerra o trabalho atual.

## O que fica para o próximo ciclo

![Ao amanhecer, um agricultor conserta a irrigação para a próxima temporada.](/blog/harvest-engineering/06-care-for-the-field.webp)

No exemplo da planilha, vale guardar um pequeno arquivo de referência e registrar como a equipe importa os valores. Assim, na próxima exportação, já sabemos o que verificar. Em outro projeto, a melhoria pode ser um teste mais fiel ou uma instrução de instalação que faltou.

Reservo tempo para experimentar a entrega antes de começar o próximo ciclo. Uso os pesos abaixo para planejar esse esforço. A investigação só entra na conta quando uma dúvida pode mudar o plano.

<figure class="harvest-figure">
<figcaption>Esforço relativo por etapa</figcaption>
<dl class="harvest-budget">
<dt>Investigar</dt><dd><i class="effort-optional" aria-hidden="true"></i><span>0–1</span></dd>
<dt>Planejar</dt><dd><i class="effort-one" aria-hidden="true"></i><span>1</span></dd>
<dt>Executar</dt><dd><i class="effort-two" aria-hidden="true"></i><span>2</span></dd>
<dt>Validar</dt><dd><i class="effort-one" aria-hidden="true"></i><span>1</span></dd>
</dl>
</figure>

Preparar o ambiente e cuidar do projeto entre ciclos ficam fora dessa conta. Quando o escopo já está claro, a execução ocupa duas das quatro partes. Posso dedicar boa parte desse tempo a outro trabalho e voltar para a pergunta que os testes ainda não responderam: a equipe consegue somar as vendas na planilha?

Para experimentar, escolha uma mudança pequena cujo resultado você consiga verificar pessoalmente. O [guia da primeira fase](/guia) ajuda a preparar esse primeiro ciclo.
