# Trabalho entre sessões

Cada sessão do Koi começa com a janela de contexto vazia. Ela encontra o plano, o último resultado e o próximo passo em .koi/run/, faz uma unidade de trabalho e grava o que a próxima sessão precisa. É isso que permite a uma execução seguir sem ninguém olhando.

## A pasta é a memória

A regra do Junji é curta: o sistema de arquivos é a memória durável, e a janela de contexto é um cache descartável. Uma sessão pode ser jogada fora a qualquer momento. A seguinte remonta a visão do projeto lendo `.koi/run/`.

É isso que deixa a execução seguir sem você. Ninguém mantém um chat longo vivo e o compacta. O `/junji goal` abre um subagente novo para cada fase, e o Yokai abre uma sessão de agente nova a cada turno. Nada importante fica só em uma transcrição, então a execução pode passar por quantas sessões precisar.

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

## O que uma sessão nova lê

Uma sessão nova lê estes arquivos, nesta ordem, antes de tocar no código:

1. `.koi/run/BOARD.json`. O campo `nextAction` guarda o próximo comando, como `/junji next`. A lista `tasks` traz as fases em ordem, cada uma com um `status`.
2. `.koi/run/NOTES.md`. Decisões que seguem adiante: fatos de que uma fase posterior depende, como "a coluna de data é guardada como texto, converta no mapper".
3. `.koi/run/CONTEXT.md`. Os fatos obrigatórios: o que é o projeto, as decisões travadas, as diretrizes permanentes como "faça commit local, nunca faça push" e a barra de verificação, com os comandos exatos que precisam passar.
4. `.koi/run/phases/phase-NN-<slug>.md` da fase em andamento. A seção Outcome registra o que a última sessão verificou.
5. `.koi/run/METHOD.md`. O protocolo de cada fase, copiado byte a byte dos templates do Junji pelo `begin`.

Uma sessão que executa uma fase não precisa do `PLAN.md`. O plano explica o porquê. O `CONTEXT.md` diz o que é obrigatório e vence quando os dois discordam.

## A vida de um cartão no quadro

Cada fase é um cartão no `BOARD.json`:

```json
{
  "id": "P2",
  "title": "Persist tasks in localStorage",
  "status": "todo",
  "description": "Save tasks on change, load on start, recover from invalid stored data. depends_on: P1.",
  "gated": false
}
```

O campo `status` passa por cinco valores. O `next` do Junji e o Yokai gravam os mesmos valores, então qualquer uma das ferramentas pode continuar uma fase que a outra começou. O `next` do Junji e o turno de Seal do Yokai movem o cartão com `koi board move`, o mesmo código de quadro que o Yokai usa. Quando falta o `koi`, o Junji pede que você o instale, e um turno do Yokai sem supervisão (por exemplo, no sandbox) edita os mesmos campos direto.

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

Uma fase que não pode rodar sem uma decisão humana tem `"gated": true`. O `next` do Junji para e pergunta a você. O Yokai para nela, a menos que você inicie com `--allow-gated`. Configurar o Yokai ou importar um plano nunca conta como essa aprovação.

Quando uma fase termina, o Seal troca a `description` do cartão por um resultado verificado de uma ou duas linhas e leva os detalhes longos para a seção Outcome do arquivo da fase. Assim o quadro continua curto o bastante para ler de relance. Uma consequência: se um cartão for reaberto depois, a descrição dele traz só o resultado, não o escopo original. O escopo continua no arquivo da fase.

Execuções antigas guardam o progresso em `.koi/run/BACKLOG.md`, com títulos como `### [todo] P2 - Persist tasks`. O Junji e o Yokai ainda leem esse formato, mas só em execuções antigas em Markdown. Uma execução usa um ou outro. Se os dois arquivos existirem, as duas ferramentas param e pedem que você escolha.

## O ponteiro da próxima ação

O `nextAction` anda por um caminho fixo: `begin`, `plan`, `refine`, depois `next` uma vez por fase e, por fim, `consolidate`. Alguns verbos nunca o mudam: `research`, `design`, `grill`, `brief` e `goal`. O `iterate` o leva de `consolidate` de volta para `next` depois de acrescentar fases. O `review` o define como `/junji next` só quando agenda correções.

Se você digita `/junji` sem verbo, o Junji lê o `nextAction` e executa ou oferece esse comando.

## Exemplo: uma execução sem ninguém olhando

Depois de planejar quatro fases, você inicia `yokai --headless --max-cost 25`. A P1 roda em um conjunto de sessões, faz o commit e é verificada no disco. A P2 começa em sessões totalmente novas. Ela só sabe o que a P1 fez pelo quadro, pela seção Outcome do arquivo da P1 e por uma nota como "as datas são guardadas como texto". Ela nunca lê a transcrição da P1.

A P3 pede aprovação, então a execução para ali e mostra o motivo. Você lê a fase, aprova e inicia de novo com `--allow-gated`. O novo processo lê os mesmos status dos cartões e começa pela P3.

Como o estado está no repositório, o agente e a máquina não importam. A mesma branch pode continuar no Codex em vez do Claude Code, ou num runner de CI em vez do seu notebook.

## O que pode dar errado

- O quadro diz que a P1 está concluída, mas o código não bate. Peça ao agente para rodar os comandos de verificação do `CONTEXT.md` e conferir o último commit antes de continuar. Não confie no quadro mais do que em um teste que falha.
- Dois cartões estão em andamento (dois status que não são `todo` nem `done`). O `next` para e pede que você deixe só um.
- O quadro sumiu. Confira se está na branch certa e na raiz do repositório. Se a execução foi consolidada, o resultado está na sua pasta de especificações e o histórico das fases está no Git.
- Você manteve um chat aberto por várias fases. Funciona, mas as sessões seguintes só vão saber o que foi gravado no disco. Confira se as notas e as seções Outcome estão completas.

## Leia em seguida

- [O que fica em .koi/](/docs/architecture/files)
- [Rodar sozinho](/docs/koi/autonomous): o `/junji goal` e o `yokai --headless` lado a lado.
- [Quando a execução para](/docs/koi/resume): o passo a passo curto.
