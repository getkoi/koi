# Verificação no disco

Um agente pode dizer que terminou uma fase sem ter terminado. O Koi decide com comandos que saem com 0 ou não, um commit que existe ou não e um cartão que diz done ou não.

A tradução desta página está em andamento. Leia o texto completo na [versão em inglês](/en/docs/architecture/verification).

<figure class="diagram" aria-labelledby="dg-contract-caption">
<figcaption id="dg-contract-caption">Quatro fatos, nenhuma opinião</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-contract-caption">
<svg viewBox="0 0 560 328" width="560" height="328" role="img" aria-labelledby="dg-contract-title dg-contract-desc">
<title id="dg-contract-title">A checagem do contrato lê quatro fatos do repositório</title>
<desc id="dg-contract-desc">Quatro fatos alimentam a checagem do contrato: o cartão está marcado como done, existe um commit novo, o gate está verde e a árvore está limpa. Quando os quatro conferem, a fase avança. O relato do próprio agente nunca conta como prova.</desc>
<defs><marker id="dg-contract-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="176" height="48" rx="4"/>
<text class="dg-label" x="88" y="48">Cartão marcado done</text>
<rect class="dg-box" x="0" y="104" width="176" height="48" rx="4"/>
<text class="dg-label" x="88" y="128">Commit novo</text>
<rect class="dg-box" x="0" y="184" width="176" height="48" rx="4"/>
<text class="dg-label" x="88" y="208">Gate verde</text>
<rect class="dg-box" x="0" y="264" width="176" height="48" rx="4"/>
<text class="dg-label" x="88" y="288">Árvore limpa</text>
<path class="dg-line" d="M180 48H264V288H180"/>
<path class="dg-line" d="M180 128H264"/>
<path class="dg-line" d="M180 208H264"/>
<path class="dg-line" d="M264 168H348" marker-end="url(#dg-contract-head)"/>
<rect class="dg-box is-solid" x="352" y="144" width="208" height="48" rx="4"/>
<text class="dg-label is-reverse" x="456" y="168">Checagem do contrato</text>
<rect class="dg-box" x="352" y="24" width="208" height="48" rx="4"/>
<text class="dg-label" x="456" y="48">Relato do agente</text>
<text class="dg-note" x="456" y="96">nunca conta como prova</text>
<path class="dg-line" d="M456 196V260" marker-end="url(#dg-contract-head)"/>
<text class="dg-note is-start" x="472" y="228">tudo confere</text>
<rect class="dg-box" x="352" y="264" width="208" height="48" rx="4"/>
<text class="dg-label" x="456" y="288">Avança</text>
</svg>
</div>
</figure>
