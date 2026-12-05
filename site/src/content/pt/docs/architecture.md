# Visão geral do sistema

O Koi é um conjunto de ferramentas que guarda uma mudança longa de engenharia no repositório, não no chat. Esta página apresenta cada parte, o que ela controla e onde as partes se encontram.

## O problema que o Koi resolve

Um agente de código esquece tudo quando o chat termina. Uma mudança que leva vinte sessões, como a migração de um framework, precisa de um lugar para guardar o plano, as decisões e o ponto a que se chegou. O Koi guarda tudo isso em arquivos dentro de `.koi/`, no seu repositório. Qualquer agente, em qualquer sessão, pode ler esses arquivos e continuar. É isso que permite a uma execução seguir sozinha, fase após fase.

## As partes

Koi é o nome do sistema inteiro, da convenção da pasta `.koi/` e do comando `koi`, que instala e confere tudo. O trabalho é feito por cinco partes.

| Parte | O que é | Do que cuida |
| --- | --- | --- |
| koi | Um programa em Rust, o binário `koi`, instalado pelo `koi-installer.sh` | Instalar as skills e o `yokai` na mesma versão (`koi setup`), as atualizações (`koi update`), o diagnóstico (`koi doctor`) e os comandos de quadro que o Junji e os turnos do Yokai chamam (`koi board status`, `koi board move`) |
| Junji | Uma skill que você instala no agente de código com `koi setup` | O método: os doze verbos, o plano, o quadro, as notas, os comandos de verificação em `CONTEXT.md` |
| Yokai | Um programa em Rust, o binário `yokai` | A execução sem supervisão: escolher a próxima fase, executá-la por meio de um agente, conferir o resultado no disco, a recuperação, o cockpit |
| Tori | Uma biblioteca em Rust dentro do Yokai | A conexão com o agente pelo Agent Client Protocol (ACP), um turno por vez ([Tori, o conector](/docs/architecture/tori)) |
| O agente | Claude Code, Codex, Cursor CLI, OpenCode, Google Antigravity ou outro agente do registry ACP | Ler código, editar arquivos, rodar comandos, fazer commits |

Você pode usar só o Junji. Digita `/junji next` no agente e ele executa uma fase enquanto você acompanha. O Yokai é opcional. Ele lê os mesmos arquivos e executa as fases por você, com um segundo turno de agente revisando cada mudança e scripts no disco decidindo se ela passou.

Tudo isso fica em um repositório só, o [getkoi/koi](https://github.com/getkoi/koi): as skills em `skills/`, o Yokai e o Tori em `crates/`, este site em `site/` e os registros de decisão em `docs/adr/`. Cada versão sai com um número e uma tag só, então o koi 1.0.0, o Yokai 1.0.0 e as skills 1.0.0 saem do mesmo commit. O `koi` e o `yokai` são distribuídos como binários, ao lado de um arquivo `koi-skills.tar.gz` de onde o `koi setup` copia as skills. O `koi board` e o Yokai usam a mesma implementação do quadro.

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

O repositório é a única coisa que as partes compartilham. O Junji nunca chama o Yokai, e o Yokai nunca chama o Junji. Os dois movem os cartões do quadro com o mesmo código: o `koi board`, para os agentes, e a cópia embutida no Yokai. O Yokai nem precisa da skill Junji instalada: ele lê `.koi/run/BOARD.json`, os planos das fases e o `CONTEXT.md` como arquivos comuns. Por isso você pode planejar em um agente no seu notebook e executar as fases com o Yokai em outra máquina.

## Quem grava o quê

Cada arquivo tem um dono. Assim, duas ferramentas não disputam o mesmo campo.

- O Junji grava os documentos do método: `PLAN.md` ou `PLAN.html`, `CONTEXT.md`, `METHOD.md`, `BOARD.json`, `NOTES.md` e `phases/`.
- O Yokai grava as próprias configurações (`.koi/yokai.yml`), os scripts de sensor revisados em `.koi/sensors/` e os registros da execução (`ledger.jsonl`, `sessions.jsonl`, `FEEDBACK.md`, `saves/`).
- O Yokai também atualiza o quadro enquanto executa uma fase. Ele muda o `status` do cartão e, depois que uma pessoa aprova, o objeto `yokai` do cartão com o tier de modelo. O Junji preserva esse objeto quando edita o cartão.
- O agente escreve o código do produto e faz o commit.

[O que fica em .koi/](/docs/architecture/files) lista cada arquivo.

## Um projeto do começo ao fim

1. `/junji begin` cria `.koi/run/` e registra o que o repositório já tem: linguagens, comandos de teste, skills.
2. `/junji plan` combina a mudança com você e grava os comandos de verificação que toda fase precisa passar.
3. `/junji refine` divide o plano em fases, guardadas como cartões no `BOARD.json`.
4. Cada fase roda com `/junji next` no agente, ou com o `yokai`. Nos dois casos, a fase termina com as verificações passando e um commit.
5. `/junji consolidate` transforma a execução em um documento na pasta de especificações do repositório e apaga `.koi/run/`. As configurações e os sensores em `.koi/` ficam para a próxima mudança.

[Trabalho entre sessões](/docs/architecture/sessions) acompanha esse caminho em detalhe.

## Leia em seguida

- [Trabalho entre sessões](/docs/architecture/sessions): o que cada sessão nova lê e como um cartão passa pelos estados.
- [Como o Yokai executa uma fase](/docs/architecture/phases): Plan, Build e Seal, e a checagem que fecha a fase.
- [Tori, o conector](/docs/architecture/tori): como o Yokai conversa com o agente, e o que ele guarda.
- [Verificação no disco](/docs/architecture/verification): por que o Yokai ignora o que o agente diz sobre o próprio trabalho.
