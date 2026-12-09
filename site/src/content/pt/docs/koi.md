# Como o Koi funciona

Você combina o que muda e como provar que funciona. O Koi executa uma fase por vez, confere cada resultado e só chama você para decidir ou para testar a entrega.

## Em três passos

1. Você planeja. No chat do agente, vocês combinam a mudança, as fases e os comandos que provam cada fase.
2. O Koi executa. Em cada fase ele faz o trabalho, roda as verificações e faz o commit. A fase seguinte só começa quando as verificações passam.
3. Você testa. Quando as fases acabam, você usa a entrega e encerra a execução.

<figure class="diagram" aria-labelledby="dg-cycle-caption">
<figcaption id="dg-cycle-caption">O ciclo de uma execução</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-cycle-caption">
<svg viewBox="0 0 560 224" width="560" height="224" role="img" aria-labelledby="dg-cycle-title dg-cycle-desc">
<title id="dg-cycle-title">Você planeja, o Koi executa fase por fase</title>
<desc id="dg-cycle-desc">Você define o plano e as fases. O Koi executa uma fase, verifica o resultado e faz o commit. Com o commit feito, começa a próxima fase. Quando a verificação não passa, a fase pede aprovação ou as fases acabam, o Koi para e chama você.</desc>
<defs><marker id="dg-cycle-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="120" height="48" rx="4"/>
<text class="dg-label" x="60" y="48">Você</text>
<path class="dg-line" d="M124 48H164" marker-end="url(#dg-cycle-head)"/>
<rect class="dg-box is-solid" x="168" y="24" width="168" height="48" rx="4"/>
<text class="dg-label is-reverse" x="252" y="48">Plano e fases</text>
<path class="dg-line" d="M340 48H380" marker-end="url(#dg-cycle-head)"/>
<rect class="dg-box" x="384" y="24" width="176" height="48" rx="4"/>
<text class="dg-label" x="472" y="48">Executa a fase</text>
<path class="dg-line" d="M512 76V140" marker-end="url(#dg-cycle-head)"/>
<rect class="dg-box" x="384" y="144" width="176" height="48" rx="4"/>
<text class="dg-label" x="472" y="168">Verifica</text>
<path class="dg-line" d="M380 168H340" marker-end="url(#dg-cycle-head)"/>
<text class="dg-note" x="360" y="132">passou</text>
<rect class="dg-box" x="168" y="144" width="168" height="48" rx="4"/>
<text class="dg-label" x="252" y="168">Commit</text>
<path class="dg-line" d="M252 140V108H432V76" marker-end="url(#dg-cycle-head)"/>
<text class="dg-note is-start" x="268" y="92">próxima fase</text>
<path class="dg-line is-dashed" d="M472 196V208H60V76" marker-end="url(#dg-cycle-head)"/>
<text class="dg-note is-start" x="76" y="112">para e chama você</text>
</svg>
</div>
</figure>

Sem o Koi, você fica ao lado do chat mandando o agente seguir. Com ele, o seu tempo vai para o começo e para o fim.

## Quando o Koi chama você

O Koi para e mostra o motivo em três casos:

| Caso | O que acontece |
| --- | --- |
| A fase pede aprovação | Você a marcou assim, e a execução espera a sua autorização |
| A fase não passa | As verificações continuam vermelhas, ou o teto de custo foi atingido |
| As fases acabaram | A entrega está pronta para você testar e encerrar |

Ele não manda notificações. [Execução autônoma](/docs/koi/autonomous) mostra como ligar uma parada a um alerta seu.

## A memória fica no repositório

Cada fase começa com o contexto vazio e lê o que precisa em `.koi/run/`, que entra no commit junto com o código:

| Arquivo | Guarda |
| --- | --- |
| `PLAN.md` | O que muda e por quê |
| `BOARD.json` | As fases, o status de cada uma e a próxima ação |
| `CONTEXT.md` | Os comandos de verificação e as regras do projeto |
| `NOTES.md` | As decisões que seguem adiante |

Por isso a execução não depende de um chat longo: ela troca de sessão, de agente ou de máquina e continua do ponto em que parou.

## Junji e Yokai

O Koi tem duas ferramentas, e as duas leem e gravam a mesma pasta.

<figure class="diagram" aria-labelledby="dg-tools-caption">
<figcaption id="dg-tools-caption">Duas ferramentas, uma pasta</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-tools-caption">
<svg viewBox="0 0 560 184" width="560" height="184" role="img" aria-labelledby="dg-tools-title dg-tools-desc">
<title id="dg-tools-title">Junji e Yokai leem e gravam a mesma pasta</title>
<desc id="dg-tools-desc">O Junji roda no chat do agente, onde planeja e executa as fases. O Yokai roda em um terminal ou no CI, onde executa e verifica as fases. Os dois leem e gravam a pasta .koi/run/, que guarda o plano, o quadro, as verificações e as notas.</desc>
<defs><marker id="dg-tools-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="240" height="48" rx="4"/>
<text class="dg-label" x="120" y="48">Junji · no chat do agente</text>
<path class="dg-line" d="M120 76V116" marker-start="url(#dg-tools-head)" marker-end="url(#dg-tools-head)"/>
<text class="dg-note is-start" x="136" y="96">planeja e executa</text>
<rect class="dg-box" x="320" y="24" width="240" height="48" rx="4"/>
<text class="dg-label" x="440" y="48">Yokai · terminal ou CI</text>
<path class="dg-line" d="M440 76V116" marker-start="url(#dg-tools-head)" marker-end="url(#dg-tools-head)"/>
<text class="dg-note is-end" x="424" y="96">executa e verifica</text>
<rect class="dg-box is-solid" x="0" y="120" width="560" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="144">.koi/run/ · plano, quadro, verificações, notas</text>
</svg>
</div>
</figure>

O [Junji](/docs/junji) é uma skill do seu agente de código. Ele planeja a mudança com você e executa as fases no chat.

O [Yokai](/docs/yokai) é um programa opcional que executa as mesmas fases em um terminal ou no CI. Ele conduz o agente e decide se a fase passou com scripts revisados e o Git, sem depender do relato do agente.

Comece só com o Junji e acrescente o Yokai quando quiser deixar a execução rodando sem você.

## Por onde começar

1. [Instale](/docs/koi/install) o koi e a skill Junji.
2. Faça a [Primeira execução](/guias/first-run) em um repositório seu.
3. [Deixe o resto rodar sozinho](/docs/koi/autonomous).

Para começar de um repositório vazio, siga [Um projeto do zero](/guias/new-project).
