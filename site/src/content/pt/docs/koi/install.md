# Instalação

Para o Koi 1.0. Instale a skill Junji no seu agente de código e, se quiser, o binário yokai com o Homebrew ou o instalador de shell. Depois confira tudo com yokai doctor.

A tradução desta página está em andamento. Leia o texto completo na [versão em inglês](/en/docs/koi/install).

```bash
npx skills add getkoi/junji
brew install getkoi/tap/koi
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/latest/download/yokai-installer.sh | sh
yokai doctor --probe
```

<figure class="diagram" aria-labelledby="dg-install-caption">
<figcaption id="dg-install-caption">Duas instalações, uma checagem</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-install-caption">
<svg viewBox="0 0 560 184" width="560" height="184" role="img" aria-labelledby="dg-install-title dg-install-desc">
<title id="dg-install-title">Instalando Yokai e Junji</title>
<desc id="dg-install-desc">Homebrew ou o instalador colocam o binário yokai no PATH, e yokai doctor confere a instalação. Separadamente, npx skills add instala a skill Junji no agente de código. O comando yokai doctor --probe também confere se o agente está autenticado.</desc>
<defs><marker id="dg-install-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="192" height="48" rx="4"/>
<text class="dg-label" x="96" y="48">Homebrew ou instalador</text>
<path class="dg-line" d="M196 48H220" marker-end="url(#dg-install-head)"/>
<rect class="dg-box" x="224" y="24" width="144" height="48" rx="4"/>
<text class="dg-label" x="296" y="48">binário yokai</text>
<path class="dg-line" d="M372 48H396" marker-end="url(#dg-install-head)"/>
<rect class="dg-box is-solid" x="400" y="24" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="480" y="48">yokai doctor</text>
<rect class="dg-box" x="0" y="120" width="192" height="48" rx="4"/>
<text class="dg-label" x="96" y="144">npx skills add</text>
<path class="dg-line" d="M196 144H220" marker-end="url(#dg-install-head)"/>
<rect class="dg-box" x="224" y="120" width="144" height="48" rx="4"/>
<text class="dg-label" x="296" y="144">Skill Junji</text>
<path class="dg-line" d="M372 144H396" marker-end="url(#dg-install-head)"/>
<rect class="dg-box" x="400" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="144">Agente de código</text>
<path class="dg-line is-dashed" d="M480 76V116" marker-end="url(#dg-install-head)"/>
<text class="dg-note is-start" x="496" y="96">--probe</text>
</svg>
</div>
</figure>
