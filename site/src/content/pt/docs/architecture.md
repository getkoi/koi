# Visão geral do sistema

O Koi guarda uma mudança longa de engenharia no repositório, não no chat. Esta página apresenta cada parte, o que ela controla e onde as partes se encontram.

A tradução desta página está em andamento. Leia o texto completo na [versão em inglês](/en/docs/architecture).

<figure class="diagram" aria-labelledby="dg-system-caption">
<figcaption id="dg-system-caption">Duas formas de conduzir os mesmos arquivos</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-system-caption">
<svg viewBox="0 0 560 376" width="560" height="376" role="img" aria-labelledby="dg-system-title dg-system-desc">
<title id="dg-system-title">Como Junji, Yokai, Tori e o agente de código se ligam</title>
<desc id="dg-system-desc">Você digita os verbos do Junji no agente de código, que carrega a skill Junji. O Yokai pode conduzir o mesmo agente: ele envia turnos pelo Tori, e o Tori fala com o agente por ACP. Nos dois casos o agente edita o código e faz commits no repositório, e o Yokai lê e verifica o repositório depois de cada fase.</desc>
<defs><marker id="dg-system-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="48">Você</text>
<path class="dg-line" d="M80 76V116" marker-end="url(#dg-system-head)"/>
<text class="dg-note is-start" x="96" y="96">verbos /junji</text>
<rect class="dg-box" x="0" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="144">Skill Junji</text>
<path class="dg-line" d="M164 144H196" marker-end="url(#dg-system-head)"/>
<rect class="dg-box" x="200" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="144">Agente de código</text>
<path class="dg-line" d="M364 144H396" marker-start="url(#dg-system-head)" marker-end="url(#dg-system-head)"/>
<rect class="dg-box" x="400" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="144">Tori · ACP</text>
<path class="dg-line" d="M480 212V172" marker-start="url(#dg-system-head)" marker-end="url(#dg-system-head)"/>
<text class="dg-note is-end" x="464" y="192">turnos, eventos</text>
<rect class="dg-box" x="400" y="216" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="240">Supervisor Yokai</text>
<path class="dg-line" d="M280 172V308" marker-end="url(#dg-system-head)"/>
<text class="dg-note is-end" x="264" y="240">edita, faz commit</text>
<path class="dg-line" d="M480 308V268" marker-end="url(#dg-system-head)"/>
<text class="dg-note is-end" x="464" y="288">lê, verifica</text>
<rect class="dg-box is-solid" x="0" y="312" width="560" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="336">Repositório: código, .koi/, histórico Git</text>
</svg>
</div>
</figure>
