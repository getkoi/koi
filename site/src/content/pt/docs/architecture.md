# Visão geral da arquitetura

O Koi guarda uma mudança longa de engenharia no repositório, e não em um chat. Esta página dá nome a cada parte, diz o que ela controla e mapeia o resto da seção.

Um agente de código esquece tudo quando o chat termina. Uma mudança que leva vinte sessões precisa de um lugar para guardar o plano, as decisões e o ponto em que parou. O Koi guarda tudo isso em arquivos na pasta `.koi/` do repositório, então qualquer agente, em qualquer sessão, lê os arquivos e continua.

## As partes

| Parte | O que é | O que controla |
| --- | --- | --- |
| koi | O binário `koi`, um programa em Rust | A instalação das skills e do `yokai` na mesma versão (`koi setup`), as atualizações, o diagnóstico (`koi doctor`) e os comandos do quadro (`koi board status`, `koi board move`) |
| Junji | Uma skill no seu agente de código | O método: os doze verbos, o plano, o quadro, as notas e os comandos de verificação no `CONTEXT.md` |
| Yokai | O binário `yokai`, um programa em Rust | A execução sem ninguém olhando: escolher a próxima fase, rodá-la por um agente, conferir o resultado no disco, a recuperação e o cockpit |
| Tori | Uma biblioteca em Rust dentro do Yokai | A conexão com o agente pelo Agent Client Protocol (ACP), um turno por vez |
| O agente | Claude Code, Codex, Cursor CLI, OpenCode, Google Antigravity ou outro agente do registry ACP | Ler o código, editar arquivos, rodar comandos e fazer commit |

<figure class="diagram" aria-labelledby="dg-system-caption">
<figcaption id="dg-system-caption">Duas formas de conduzir os mesmos arquivos</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-system-caption">
<svg viewBox="0 0 560 376" width="560" height="376" role="img" aria-labelledby="dg-system-title dg-system-desc">
<title id="dg-system-title">Como Junji, Yokai, Tori e o agente de código se ligam</title>
<desc id="dg-system-desc">Você digita os verbos do Junji no agente de código, que carrega a skill Junji. O Yokai pode conduzir o mesmo agente: ele envia turnos pelo Tori, e o Tori fala com o agente por ACP. Nos dois casos o agente edita o código e faz commits no repositório, move os cartões do BOARD.json pela CLI koi, e o Yokai lê e verifica o repositório depois de cada fase.</desc>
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
<path class="dg-line" d="M216 172V192H72V212" marker-end="url(#dg-system-head)"/>
<rect class="dg-box" x="0" y="216" width="144" height="48" rx="4"/>
<text class="dg-label" x="72" y="240">CLI koi</text>
<path class="dg-line" d="M72 268V308" marker-end="url(#dg-system-head)"/>
<text class="dg-note is-start" x="88" y="288">BOARD.json</text>
<rect class="dg-box is-solid" x="0" y="312" width="560" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="336">Repositório: código, .koi/, histórico Git</text>
</svg>
</div>
</figure>

Você pode usar o Junji sozinho: envia `/junji next` e o agente executa uma fase enquanto você acompanha. O Yokai é opcional. Ele lê os mesmos arquivos e executa as fases por você, com um segundo turno de agente revisando cada mudança e scripts no disco decidindo se ela passou.

O repositório é a única coisa que as partes compartilham. O Junji nunca chama o Yokai, e o Yokai nunca chama o Junji. O Yokai nem precisa da skill Junji instalada, porque lê o quadro, os planos das fases e o `CONTEXT.md` como arquivos comuns. Por isso você pode planejar em um agente no seu notebook e executar as fases com o Yokai em outra máquina.

Tudo sai de um repositório só, o [getkoi/koi](https://github.com/getkoi/koi), em uma versão só: o koi, o Yokai e as skills de uma release vêm do mesmo commit.

## Uma execução do começo ao fim

1. `/junji begin` cria `.koi/run/` e registra o que o repositório já tem: linguagens, comandos de teste, skills.
2. `/junji plan` combina a mudança com você e grava os comandos de verificação que toda fase precisa passar.
3. `/junji refine` divide o plano em fases, guardadas como cartões no `BOARD.json`.
4. Cada fase roda pelo `/junji next` no seu agente, ou pelo `yokai`. Nos dois casos, ela termina com as verificações passando e um commit.
5. `/junji consolidate` transforma a execução em um documento na pasta de especificações do repositório e apaga `.koi/run/`. As configurações e os sensores em `.koi/` ficam para a próxima mudança.

## Por onde continuar

A seção responde a uma pergunta por página, nesta ordem.

| Pergunta | Página |
| --- | --- |
| Onde fica o estado, e quem grava? | [A memória fica no repositório](/docs/architecture/files) |
| O que acontece dentro de uma fase? | [Como uma fase roda](/docs/architecture/phases) |
| Como o Koi sabe que uma fase terminou? | [Verificação no disco](/docs/architecture/verification) |
| O que acontece quando uma fase falha? | [Recuperação](/docs/architecture/recovery) |
| Como o Yokai fala com o agente? | [Tori, o conector](/docs/architecture/tori) |
| Qual modelo roda cada turno? | [Tiers de modelo](/docs/architecture/models) |
| Onde o agente roda? | [Modo sandbox](/docs/architecture/sandbox) |
| O que você vê enquanto roda? | [Cockpit e modo headless](/docs/architecture/interfaces) |
| Por que o Koi foi desenhado assim? | [Decisões de arquitetura](/docs/architecture/decisions) |
