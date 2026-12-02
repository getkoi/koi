# Modo sandbox

No modo sandbox, o yokai do host inicia uma VM Linux e roda um segundo yokai dentro dela. O agente e os sensores rodam na VM, e o repositório fica montado no mesmo caminho.

A tradução desta página está em andamento. Leia o texto completo na [versão em inglês](/en/docs/architecture/sandbox).

<figure class="diagram" aria-labelledby="dg-sandbox-caption">
<figcaption id="dg-sandbox-caption">O supervisor vai para dentro da VM</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-sandbox-caption">
<svg viewBox="0 0 560 320" width="560" height="320" role="img" aria-labelledby="dg-sandbox-title dg-sandbox-desc">
<title id="dg-sandbox-title">Lançador no host, VM Linux e o repositório compartilhado</title>
<desc id="dg-sandbox-desc">O yokai no host lê as configurações do repositório e inicia o yokai interno numa VM Linux gerida pelo sbx ou pelo container. Dentro da VM, o yokai interno fala com o agente de código por ACP e roda os sensores. O agente edita arquivos e os sensores leem a árvore do repositório, montado na VM no mesmo caminho do host.</desc>
<defs><marker id="dg-sandbox-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="56" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="80">yokai no host</text>
<path class="dg-line" d="M164 80H212" marker-end="url(#dg-sandbox-head)"/>
<text class="dg-note" x="188" y="64">exec</text>
<rect class="dg-box is-group" x="200" y="8" width="360" height="232" rx="4"/>
<text class="dg-note is-start" x="224" y="32">VM Linux · sbx ou container</text>
<rect class="dg-box" x="216" y="56" width="144" height="48" rx="4"/>
<text class="dg-label" x="288" y="80">yokai interno</text>
<path class="dg-line" d="M364 80H388" marker-start="url(#dg-sandbox-head)" marker-end="url(#dg-sandbox-head)"/>
<rect class="dg-box" x="392" y="56" width="160" height="48" rx="4"/>
<text class="dg-label" x="472" y="80">Agente de código</text>
<path class="dg-line" d="M288 108V148" marker-end="url(#dg-sandbox-head)"/>
<rect class="dg-box" x="216" y="152" width="144" height="48" rx="4"/>
<text class="dg-label" x="288" y="176">Sensores</text>
<path class="dg-line" d="M80 108V260" marker-end="url(#dg-sandbox-head)"/>
<text class="dg-note is-start" x="96" y="184">lê configurações</text>
<path class="dg-line" d="M472 108V260" marker-end="url(#dg-sandbox-head)"/>
<text class="dg-note is-end" x="456" y="184">edita</text>
<path class="dg-line" d="M288 204V260" marker-end="url(#dg-sandbox-head)"/>
<rect class="dg-box is-solid" x="0" y="264" width="560" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="288">Repositório, montado no mesmo caminho</text>
</svg>
</div>
</figure>
