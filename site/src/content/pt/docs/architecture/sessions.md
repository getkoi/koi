# Trabalho entre sessões

Cada sessão começa com a janela de contexto vazia. Ela encontra o plano, o último resultado e o próximo passo em .koi/run/, faz uma unidade de trabalho e grava o que a próxima sessão precisa.

A tradução desta página está em andamento. Leia o texto completo na [versão em inglês](/en/docs/architecture/sessions).

<figure class="diagram" aria-labelledby="dg-handoff-caption">
<figcaption id="dg-handoff-caption">As sessões nunca falam entre si</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-handoff-caption">
<svg viewBox="0 0 560 280" width="560" height="280" role="img" aria-labelledby="dg-handoff-title dg-handoff-desc">
<title id="dg-handoff-title">Três sessões passam o trabalho adiante pelo repositório</title>
<desc id="dg-handoff-desc">A sessão 1 roda no Claude Code e grava o resultado no repositório. Depois o contexto dela é descartado. A sessão 2 roda no Codex: lê o repositório, continua e grava de volta. A sessão 3 é o Yokai, que faz o mesmo. As sessões não têm ligação direta; cada uma lê e grava na pasta .koi/run/ e no histórico Git.</desc>
<defs><marker id="dg-handoff-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="200" height="48" rx="4"/>
<text class="dg-label" x="100" y="48">Sessão 1 · Claude Code</text>
<rect class="dg-box" x="0" y="120" width="200" height="48" rx="4"/>
<text class="dg-label" x="100" y="144">Sessão 2 · Codex</text>
<rect class="dg-box" x="0" y="216" width="200" height="48" rx="4"/>
<text class="dg-label" x="100" y="240">Sessão 3 · Yokai</text>
<path class="dg-line is-dashed" d="M100 76V116" marker-end="url(#dg-handoff-head)"/>
<text class="dg-note is-start" x="116" y="96">contexto descartado</text>
<path class="dg-line is-dashed" d="M100 172V212" marker-end="url(#dg-handoff-head)"/>
<text class="dg-note is-start" x="116" y="192">contexto descartado</text>
<path class="dg-line" d="M204 48H356" marker-end="url(#dg-handoff-head)"/>
<text class="dg-note" x="280" y="32">grava o resultado</text>
<path class="dg-line" d="M204 144H356" marker-start="url(#dg-handoff-head)" marker-end="url(#dg-handoff-head)"/>
<text class="dg-note" x="280" y="128">lê, depois grava</text>
<path class="dg-line" d="M204 240H356" marker-start="url(#dg-handoff-head)" marker-end="url(#dg-handoff-head)"/>
<text class="dg-note" x="280" y="224">lê, depois grava</text>
<rect class="dg-box is-solid" x="360" y="24" width="200" height="240" rx="4"/>
<text class="dg-label is-reverse" x="460" y="132">Repositório</text>
<text class="dg-label is-reverse" x="460" y="156">.koi/run/ e Git</text>
</svg>
</div>
</figure>

<figure class="diagram" aria-labelledby="dg-card-caption">
<figcaption id="dg-card-caption">Um cartão passa por cinco estados</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-card-caption">
<svg viewBox="0 0 560 168" width="560" height="168" role="img" aria-labelledby="dg-card-title dg-card-desc">
<title id="dg-card-title">Status do cartão, de todo a done</title>
<desc id="dg-card-desc">O cartão começa como todo. Vira planning no ato Plan, building no ato Build e sealing no ato Seal, e depois done. Se o gate falhar depois do Seal, o cartão volta para todo e a próxima execução roda a fase de novo.</desc>
<defs><marker id="dg-card-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="80" height="48" rx="4"/>
<text class="dg-label" x="40" y="48">todo</text>
<path class="dg-line" d="M84 48H116" marker-end="url(#dg-card-head)"/>
<rect class="dg-box" x="120" y="24" width="80" height="48" rx="4"/>
<text class="dg-label" x="160" y="48">planning</text>
<path class="dg-line" d="M204 48H236" marker-end="url(#dg-card-head)"/>
<rect class="dg-box" x="240" y="24" width="80" height="48" rx="4"/>
<text class="dg-label" x="280" y="48">building</text>
<path class="dg-line" d="M324 48H356" marker-end="url(#dg-card-head)"/>
<rect class="dg-box" x="360" y="24" width="80" height="48" rx="4"/>
<text class="dg-label" x="400" y="48">sealing</text>
<path class="dg-line" d="M444 48H476" marker-end="url(#dg-card-head)"/>
<rect class="dg-box" x="480" y="24" width="80" height="48" rx="4"/>
<text class="dg-label" x="520" y="48">done</text>
<text class="dg-note" x="160" y="96">Plan</text>
<text class="dg-note" x="280" y="96">Build</text>
<text class="dg-note" x="400" y="96">Seal</text>
<path class="dg-line is-dashed" d="M520 76V136H40V80" marker-end="url(#dg-card-head)"/>
<text class="dg-note" x="280" y="152">gate vermelho após o Seal reabre o cartão</text>
</svg>
</div>
</figure>
