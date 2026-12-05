# Como o Koi funciona

Você define o que muda e como provar que funciona. O Koi executa as fases sozinho, verifica cada uma e só chama você quando precisa de uma decisão ou quando a entrega está pronta para você testar.

## Você planeja, o Koi executa

Imagine que você pede a um agente para migrar uma rota de API. Sem o Koi, você fica ao lado do chat. O agente termina uma etapa, você lê e manda seguir. Quase todo esse tempo é espera.

Com o Koi, o seu tempo vai para o começo. Você e o agente combinam o que muda e como provar que funciona: um plano, uma lista de fases e os comandos que precisam passar em cada uma. Depois, o Koi executa as fases sozinho. Cada fase lê o repositório, faz o trabalho, roda as verificações e faz o commit. A fase seguinte só começa quando as verificações passam.

<figure class="harvest-figure">
<figcaption>Quem faz o quê</figcaption>
<ol class="harvest-path">
<li><strong>Você decide</strong><span>A mudança, as fases e as verificações que provam que cada uma funciona.</span></li>
<li><strong>O Koi executa</strong><span>Cada fase planeja, altera o código, roda as verificações e faz o commit. Depois começa a próxima.</span></li>
<li><strong>O Koi chama você</strong><span>Quando uma fase pede sua aprovação, quando não consegue seguir ou quando a entrega está pronta para testar.</span></li>
</ol>
</figure>

## Quando o Koi chama você

O Koi não manda notificações. Quando precisa de uma pessoa, ele para e mostra o motivo:

- Uma fase pede aprovação. Você a marcou assim, então a execução espera você.
- Uma fase não consegue passar. As verificações continuam vermelhas, ou o teto de custo foi atingido. A execução para com o motivo na tela: `HALT` no cockpit do Yokai, ou código de saída `2` no modo headless.
- Não sobrou nenhuma fase. A entrega está pronta para você testar. Encerrar a execução com `/junji consolidate` sempre precisa de uma pessoa.

No modo headless, você pode ligar o código de saída `2` a um alerta seu. [Rodar sozinho](/docs/koi/autonomous) tem as receitas.

## Por que ele consegue rodar sozinho

Toda fase começa com a janela de contexto vazia. O que ela precisa está em `.koi/run/`, no commit junto com o código: o plano, o quadro, as decisões e o resultado de cada fase. Por isso a execução não depende de um chat longo. Ela pode passar por muitas sessões, trocar de agente ou continuar em outra máquina a partir da mesma branch. Se a execução parar no meio, a próxima continua a partir do status do cartão. Veja [Quando a execução para](/docs/koi/resume).

## Duas ferramentas, uma pasta

O [Junji](/docs/junji) é uma skill para o seu agente de código. Ele examina o repositório, planeja a mudança com você e a divide em fases no quadro. O `/junji next` executa uma fase enquanto você acompanha. O `/junji goal` executa as fases uma depois da outra, sozinho, no chat do seu agente. Cada fase termina com as verificações do projeto passando e um commit.

O [Yokai](/docs/yokai) é um programa opcional que executa essas fases em um terminal, em um servidor ou no CI. Ele lê o mesmo quadro, conduz um agente por cada fase e usa um segundo turno de agente para revisar a mudança. Para decidir se a fase passou, roda scripts revisados e confere o Git. Ele nunca aceita a palavra do agente como prova.

Comece só com o Junji. Adicione o Yokai quando quiser juiz, recuperação e teto de custo, ou uma execução que não dependa do chat do agente aberto. As partes arriscadas continuam com você: marque uma fase com aprovação e nenhuma das duas ferramentas a executa sem a sua autorização explícita.

A [Visão geral do sistema](/docs/architecture) mostra como as partes se ligam.

## Por onde começar

1. [Instale](/docs/koi/install) a skill Junji e, se quiser, o Yokai.
2. Siga a [Primeira execução](/docs/koi/quickstart) em um repositório existente, ou o [passo a passo](/docs/koi/greenfield) para criar um app pequeno a partir de um repositório vazio.
3. [Deixe o resto rodar sozinho](/docs/koi/autonomous).

Para ver todos os verbos do Junji em uma execução, siga o [tutorial do Junji](/docs/junji/guide).

Se quiser só experimentar, o [prompt da primeira execução](/guia) é uma única mensagem para colar no seu agente.

## Próximas cartas

- [![](/art/verbs/junji-card.webp) Junji · Preparar uma mudança no seu agente](/docs/junji)
- [![](/art/verbs/yokai-card.webp) Yokai · Executar fases preparadas](/docs/yokai)
