# Recuperar uma fase

Se o agente não conseguir avançar, o Yokai pode diagnosticar o problema, reparar registros ou devolver a fase à implementação.

## Identifique a falha

Abra `.koi/run/RECOVERY.md` para encontrar o episódio em `saves/`. Confira o commit e o resultado do sensor. Se o código passou nos testes mas faltou registrar o resultado, a recuperação tenta reparar o quadro.

<figure class="diagram" aria-labelledby="dg-recovery-caption">
<figcaption id="dg-recovery-caption">Todo caminho de recuperação termina no contrato</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-recovery-caption">
<svg viewBox="0 0 560 376" width="560" height="376" role="img" aria-labelledby="dg-recovery-title dg-recovery-desc">
<title id="dg-recovery-title">Repair, Diagnose, Fix e outro Build</title>
<desc id="dg-recovery-desc">Uma falha de contrato ou de Build vai para o Repair quando o gate está verde e só falta registro, e para o Diagnose nos outros casos. O Diagnose escolhe uma de três ações: repair, corrigir os arquivos da execução ou conceder outro Build. Repair, Fix e o novo Build terminam com o supervisor verificando o contrato de novo.</desc>
<defs><marker id="dg-recovery-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="168" y="24" width="224" height="48" rx="4"/>
<text class="dg-label" x="280" y="48">Falha de contrato ou Build</text>
<path class="dg-line" d="M280 76V96H80V116" marker-end="url(#dg-recovery-head)"/>
<path class="dg-line" d="M280 96H480V116" marker-end="url(#dg-recovery-head)"/>
<text class="dg-note" x="168" y="84">gate verde, só registro</text>
<text class="dg-note" x="392" y="84">outros casos</text>
<rect class="dg-box" x="0" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="144">Repair</text>
<rect class="dg-box" x="400" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="144">Diagnose</text>
<path class="dg-line" d="M396 144H164" marker-end="url(#dg-recovery-head)"/>
<text class="dg-note" x="280" y="132">repair</text>
<path class="dg-line" d="M520 172V212" marker-end="url(#dg-recovery-head)"/>
<text class="dg-note is-start" x="528" y="192">fix</text>
<path class="dg-line" d="M440 172V196H280V212" marker-end="url(#dg-recovery-head)"/>
<text class="dg-note" x="360" y="184">grant_build</text>
<rect class="dg-box" x="200" y="216" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="240">Novo Build</text>
<rect class="dg-box" x="400" y="216" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="240">Fix nos arquivos</text>
<path class="dg-line" d="M80 172V308" marker-end="url(#dg-recovery-head)"/>
<path class="dg-line" d="M280 268V308" marker-end="url(#dg-recovery-head)"/>
<path class="dg-line" d="M480 268V308" marker-end="url(#dg-recovery-head)"/>
<rect class="dg-box is-solid" x="0" y="312" width="560" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="336">Verifica o contrato de novo</text>
</svg>
</div>
</figure>

Uma falha no produto volta para implementação e verificação. Os limites de custo e tokens continuam valendo. Para parar na primeira falha de contrato, configure `recovery: false` no arquivo do Yokai.
