# Instalação

Para o Koi 1.0 alpha. Instale a skill Junji no seu agente de código e, se quiser, o binário yokai com o instalador de shell. Depois, confira a instalação com yokai doctor.

Estas instruções valem para o Koi 1.0 alpha. Versões anteriores eram instaladas a partir de um clone com `./install.sh`. Se você usava o antigo comando `koi`, veja [Migrar da CLI do Koi](/docs/koi/cli).

## O que você instala

São duas instalações separadas, e talvez você só precise da primeira.

- A skill Junji vai para o seu agente de código. Ela basta para planejar e executar fases você mesmo com `/junji next`.
- O binário `yokai` executa fases preparadas sem supervisão. Instale quando quiser isso.

Não existe um executável `koi`. Koi é o nome do sistema e da pasta `.koi/`.

<figure class="diagram" aria-labelledby="dg-install-caption">
<figcaption id="dg-install-caption">Duas instalações, uma checagem</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-install-caption">
<svg viewBox="0 0 560 184" width="560" height="184" role="img" aria-labelledby="dg-install-title dg-install-desc">
<title id="dg-install-title">Instalando Yokai e Junji</title>
<desc id="dg-install-desc">O instalador de shell coloca o binário yokai no PATH, e yokai doctor confere a instalação. Separadamente, npx skills add instala a skill Junji no agente de código. O comando yokai doctor --probe também confere se o agente está autenticado.</desc>
<defs><marker id="dg-install-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="192" height="48" rx="4"/>
<text class="dg-label" x="96" y="48">Instalador de shell</text>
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

## 1. Instale um agente de código

Instale um dos agentes que o Yokai aceita e entre na sua conta nele: Claude Code, Codex, Cursor CLI ou OpenCode. Se você só usa o Junji, qualquer agente que carregue skills funciona.

Para o Yokai, o Claude Code e o Codex também precisam do Node.js. O Yokai inicia o adaptador ACP deles (`claude-agent-acp` ou `codex-acp`) a partir do seu `PATH`, se estiver instalado. Se não estiver, usa `npx -y`. [Comandos do Yokai](/docs/yokai/cli#login-dos-agentes) mostra como cada agente faz login.

## 2. Instale a skill Junji

Em um terminal, em qualquer pasta:

```bash
npx skills add getkoi/koi --skill junji
```

Se o agente já estava aberto, reinicie-o ou recarregue as skills. Digite `/junji` no agente para confirmar que ele vê a skill.

No Claude Code, você também pode instalar a skill como plugin. Junji, Yokai e este site ficam em um repositório só, o [getkoi/koi](https://github.com/getkoi/koi), que também é o marketplace de plugins:

```text
/plugin marketplace add getkoi/koi
/plugin install junji@getkoi
```

A skill auxiliar do Yokai, opcional, instala do mesmo jeito: `npx skills add getkoi/koi --skill yokai` ou `/plugin install yokai@getkoi`.

Os comandos de quadro do Junji rodam um script pequeno dentro da skill, então o agente precisa do Node.js 18 ou mais novo para usá-los. Sem Node, o agente edita os mesmos campos do quadro à mão.

## 3. Instale o Yokai (opcional)

No macOS ou no Linux, rode o instalador de shell desta versão:

<!-- x-release-please-start-version -->
```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.1/yokai-installer.sh | sh
```
<!-- x-release-please-end -->

O instalador coloca o `yokai` em `$CARGO_HOME/bin`, que é `~/.cargo/bin` se você não mudou nada. Confira se essa pasta está no seu `PATH`.

O instalador também coloca o `yokai-update` ao lado do `yokai`. Rode-o para atualizar para a versão mais nova. Enquanto o Koi estiver em alpha, beta ou release candidate, use `yokai-update --prerelease`, porque sem a opção ele ignora as pré-versões. Rodar de novo o comando do instalador de uma versão mais nova também funciona.

## 4. Confira a instalação

Rode o doctor na raiz de um repositório Git:

```bash
yokai doctor
```

Ele confere o Git, o agente e o adaptador, os arquivos da execução e a revisão do gate, sem mudar nada. Também avisa quando a skill Junji está faltando e mostra o comando, `npx skills add getkoi/koi --skill junji` (no Claude Code, cita também o plugin, `/plugin install junji@getkoi`). A skill auxiliar do Yokai é opcional. O doctor a menciona com `npx skills add getkoi/koi --skill yokai`. Adicione `--probe` para também contatar o agente configurado e confirmar que ele está logado:

```bash
yokai doctor --probe
```

Em um repositório sem execução do Junji, o doctor aponta que falta a pasta de trabalho. Isso é esperado. Rode `/junji begin` no agente primeiro.

## Modo sandbox

O modo sandbox não pede nada a mais. Na primeira execução em sandbox, o Yokai baixa da release do GitHub o `yokai` para Linux da mesma versão, confere o sha256 e guarda uma cópia. `yokai doctor` mostra qual cópia será usada. Veja [Modo sandbox](/docs/architecture/sandbox#binários-linux).

## O que pode dar errado

- `yokai: command not found` depois do instalador de shell. Adicione `~/.cargo/bin` ao `PATH` e abra um terminal novo.
- O agente não reconhece `/junji`. A skill foi instalada para outro agente, ou o agente não foi reiniciado.
- `yokai doctor --probe` falha no Claude Code ou no Codex com erro de adaptador. Instale o Node.js para ter o `npx` e tente de novo.
- O doctor diz que o agente não está configurado. Faça login pelo próprio agente, por exemplo `claude auth login`, ou `/connect` no OpenCode. O Yokai não tem login próprio.

Próximo passo: [Primeira execução](/docs/koi/quickstart).
