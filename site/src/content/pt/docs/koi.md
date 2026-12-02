# Como o Koi funciona

O Koi guarda uma mudança longa no seu repositório, para que qualquer agente de código, em qualquer sessão, possa continuar de onde parou. O Junji planeja e executa o trabalho dentro do seu agente. O Yokai pode executar as fases preparadas por você.

## O que passa de um chat para o outro

Imagine que você pede a um agente testes para dois casos de uma API: o pedido existe ou não existe. O primeiro teste passa e você fecha o chat. Amanhã, um chat novo não sabe nada disso.

Com o Koi, a primeira sessão deixa um registro no disco:

<figure class="harvest-figure">
<figcaption>Retomando o segundo teste</figcaption>
<ol class="harvest-path">
<li><strong>Primeira sessão</strong><span>O agente faz o commit do teste que passou e escreve o resultado no arquivo da fase.</span></li>
<li><strong>No repositório</strong><span><code>.koi/run/BOARD.json</code> marca a primeira fase como concluída e indica o caso do pedido inexistente como o próximo.</span></li>
<li><strong>Nova sessão</strong><span>O agente lê o quadro, confere o teste e começa o caso do pedido inexistente.</span></li>
</ol>
</figure>

Esses arquivos entram no commit junto com o código. Você pode retomar dias depois, ou em outra máquina, só fazendo checkout da branch.

## Duas ferramentas, uma pasta

O [Junji](/docs/junji) é uma skill para o seu agente de código. Ele examina o repositório, planeja a mudança com você e a divide em fases no quadro. Você executa uma fase por vez com `/junji next`. Cada fase termina com as verificações do projeto passando e um commit.

O [Yokai](/docs/yokai) é um programa opcional que executa essas fases sem você. Ele lê o mesmo quadro, conduz um agente por cada fase e usa um segundo turno de agente para revisar a mudança. Para decidir se a fase passou, roda scripts revisados e confere o Git. Ele nunca aceita a palavra do agente como prova.

Comece só com o Junji. Adicione o Yokai quando tiver um plano revisado e quiser que as fases rodem durante a noite. As partes arriscadas continuam com você: marque uma fase com aprovação e nenhuma das duas ferramentas a executa sem a sua autorização explícita.

A [Visão geral do sistema](/docs/architecture) mostra como as partes se ligam.

## Comece

1. [Instale](/docs/koi/install) a skill Junji e, se quiser, o Yokai.
2. Siga a [Primeira execução](/docs/koi/quickstart) em um repositório existente, ou o [passo a passo](/docs/koi/greenfield) para criar um app pequeno a partir de um repositório vazio.
3. Abra um chat novo e [retome o trabalho](/docs/koi/resume).

Se quiser só experimentar, o [prompt da primeira execução](/guia) é uma única mensagem para colar no seu agente.

## Próximas cartas

- [![](/art/verbs/junji-card.webp) Junji · Preparar uma mudança no seu agente](/docs/junji)
- [![](/art/verbs/yokai-card.webp) Yokai · Executar fases preparadas](/docs/yokai)
