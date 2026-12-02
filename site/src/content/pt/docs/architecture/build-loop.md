# Verificar uma fase

O Yokai planeja a fase, pede a implementação ao agente e confere o resultado antes de registrar a conclusão.

## Durante a implementação

Os sensores rodam os comandos que o projeto definiu. Se houver falha, a saída identifica a verificação que precisa de correção. O arquivo `.koi/run/FEEDBACK.md` acompanha o trabalho em andamento.

<figure class="diagram" aria-labelledby="dg-build-caption">
<figcaption id="dg-build-caption">Os sensores decidem, o juiz só pode vetar</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-build-caption">
<svg viewBox="0 0 560 232" width="560" height="232" role="img" aria-labelledby="dg-build-title dg-build-desc">
<title id="dg-build-title">Uma iteração do Build e suas duas saídas</title>
<desc id="dg-build-desc">O turno do coder edita a árvore e os sensores rodam. Se algum sensor ficar vermelho, a falha vai para FEEDBACK.md. Se todos ficarem verdes, o turno do juiz revisa o diff. Um achado bloqueante também vai para FEEDBACK.md. Sem achado bloqueante, o Build convergiu. FEEDBACK.md alimenta o próximo turno do coder.</desc>
<defs><marker id="dg-build-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="40" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="64">Turno do coder</text>
<path class="dg-line" d="M164 64H196" marker-end="url(#dg-build-head)"/>
<rect class="dg-box" x="200" y="40" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="64">Sensores</text>
<path class="dg-line" d="M364 64H396" marker-end="url(#dg-build-head)"/>
<text class="dg-note" x="380" y="24">tudo verde</text>
<rect class="dg-box" x="400" y="40" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="64">Turno do juiz</text>
<path class="dg-line" d="M248 92V164" marker-end="url(#dg-build-head)"/>
<text class="dg-note is-end" x="232" y="128">algum vermelho</text>
<path class="dg-line" d="M440 92V120H312V164" marker-end="url(#dg-build-head)"/>
<text class="dg-note" x="376" y="108">achado bloqueante</text>
<path class="dg-line" d="M520 92V164" marker-end="url(#dg-build-head)"/>
<text class="dg-note is-end" x="504" y="140">nada bloqueia</text>
<rect class="dg-box" x="200" y="168" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="192">FEEDBACK.md</text>
<rect class="dg-box is-solid" x="400" y="168" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="480" y="192">Convergiu</text>
<path class="dg-line" d="M196 192H80V92" marker-end="url(#dg-build-head)"/>
<text class="dg-note is-start" x="96" y="152">próxima iteração</text>
</svg>
</div>
</figure>

## Ao fechar a fase

O driver verifica o commit, as alterações pendentes e os sensores. Uma falha depois do fechamento pode reabrir a fase. Veja [recuperação](/docs/architecture/recovery) para entender a próxima tentativa.
