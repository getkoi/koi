# Tiers de modelo

Cada fase recebe um tier de capacidade, cada tier lista candidatos de agente e modelo em ordem, e cada turno usa o primeiro candidato que abre.

A tradução desta página está em andamento. Leia o texto completo na [versão em inglês](/en/docs/architecture/models).

<figure class="diagram" aria-labelledby="dg-tiers-caption">
<figcaption id="dg-tiers-caption">Do tier da fase ao agente que responde</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-tiers-caption">
<svg viewBox="0 0 560 272" width="560" height="272" role="img" aria-labelledby="dg-tiers-title dg-tiers-desc">
<title id="dg-tiers-title">Como o tier é resolvido e os candidatos são tentados</title>
<desc id="dg-tiers-desc">O tier da fase, no cartão do quadro, escolhe uma faixa. Um ajuste por papel no yokai.yml pode elevar a faixa para um tipo de turno. A faixa lista candidatos em ordem. O turno abre com o primeiro candidato; se ele estiver inacessível, limitado ou instável, o Yokai registra um skip e tenta o segundo.</desc>
<defs><marker id="dg-tiers-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="184" y="24" width="176" height="48" rx="4"/>
<text class="dg-label" x="272" y="48">Ajuste por papel</text>
<path class="dg-line" d="M272 76V116" marker-end="url(#dg-tiers-head)"/>
<text class="dg-note is-start" x="288" y="96">roles.&lt;role&gt;.tier</text>
<rect class="dg-box" x="0" y="120" width="144" height="48" rx="4"/>
<text class="dg-label" x="72" y="144">Tier da fase</text>
<path class="dg-line" d="M148 144H180" marker-end="url(#dg-tiers-head)"/>
<rect class="dg-box" x="184" y="120" width="176" height="48" rx="4"/>
<text class="dg-label" x="272" y="144">Faixa: high</text>
<path class="dg-line" d="M364 144H396" marker-end="url(#dg-tiers-head)"/>
<rect class="dg-box is-solid" x="400" y="120" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="480" y="144">1º candidato</text>
<path class="dg-line is-dashed" d="M480 172V212" marker-end="url(#dg-tiers-head)"/>
<text class="dg-note is-end" x="464" y="192">no skip</text>
<rect class="dg-box" x="400" y="216" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="240">2º candidato</text>
</svg>
</div>
</figure>
