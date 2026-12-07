# Como o Yokai executa uma fase

O Yokai executa toda fase em três atos: Plan, Build e Seal. Depois confere quatro fatos no disco antes de seguir. Esta página acompanha uma fase do quadro até o commit.

## As partes de uma execução

O supervisor do Yokai é um ciclo. Ele escolhe a próxima fase, a executa, confere o resultado e decide se continua, para ou termina. Ele não sabe nada sobre como o código deveria ficar. Esse conhecimento está no agente e nos arquivos de `.koi/run/`.

Pegue uma fase do passo a passo do Daylist: P2, "Persist tasks in localStorage". Quando você roda `yokai --once`, o supervisor lê `.koi/run/BOARD.json`, encontra a P2 como o primeiro cartão `todo`, lê o tier de modelo revisado dela e escolhe um agente e um modelo para cada turno a partir das suas configurações.

O supervisor nunca edita código de produto. Ele envia um prompt ao agente, um turno por vez, por meio do Tori. O Tori fala o Agent Client Protocol (ACP). O Yokai diz ao Tori qual programa iniciar: o binário ACP do agente no seu `PATH` (`claude-agent-acp`, `codex-acp`, `cursor-agent acp`, `opencode acp`) ou, se não houver, a versão que você instalou do registry ACP com `koi agents install`. O Tori nunca baixa nada. As mensagens trafegam pela entrada e saída padrão do processo do agente. Veja [Registry de agentes](/docs/koi/agent-registry).

<figure class="diagram" aria-labelledby="dg-shared-ground-caption">
<figcaption id="dg-shared-ground-caption">O repositório é o ponto de encontro</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-shared-ground-caption">
<svg viewBox="0 0 560 240" width="560" height="240" role="img" aria-labelledby="dg-shared-ground-title dg-shared-ground-desc">
<title id="dg-shared-ground-title">O Yokai e o agente de código se encontram no repositório</title>
<desc id="dg-shared-ground-desc">O supervisor do Yokai conversa com o Tori, e o Tori conversa com o agente de código pelo ACP. O agente altera o código e faz commits no repositório. O supervisor lê os arquivos, o histórico do Git e os resultados dos testes nesse mesmo repositório.</desc>
<defs><marker id="dg-shared-ground-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="48">Supervisor do Yokai</text>
<rect class="dg-box" x="200" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="48">Tori · ACP</text>
<rect class="dg-box" x="400" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="48">Agente de código</text>
<path class="dg-line" d="M164 48h32" marker-start="url(#dg-shared-ground-head)" marker-end="url(#dg-shared-ground-head)"/>
<path class="dg-line" d="M364 48h32" marker-start="url(#dg-shared-ground-head)" marker-end="url(#dg-shared-ground-head)"/>
<path class="dg-line" d="M80 160V80" marker-end="url(#dg-shared-ground-head)"/>
<text class="dg-note is-start" x="96" y="120">lê arquivos, Git, testes</text>
<path class="dg-line" d="M480 80v80" marker-end="url(#dg-shared-ground-head)"/>
<text class="dg-note is-end" x="464" y="120">altera e faz commit</text>
<rect class="dg-box is-solid" x="0" y="168" width="560" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="192">Repositório: código, .koi/run/, histórico do Git</text>
</svg>
</div>
</figure>

## Um turno por ACP

Um turno é um prompt e o trabalho do agente até ele parar. Cada turno segue a mesma troca:

1. `initialize`: o Tori confere se o agente fala a versão 1 do ACP. O Tori não oferece ao agente nenhuma capacidade extra, como acesso a arquivos ou a terminal.
2. `session/new`: o Tori abre uma sessão na pasta do repositório. Um turno interrompido pode se religar com `session/resume` ou `session/load`.
3. `session/prompt`: o Tori envia o prompt do turno. Enquanto o agente trabalha, mensagens `session/update` trazem ao cockpit o texto, os pensamentos, as chamadas de ferramenta e as edições de arquivo.

Quando o agente pede permissão para usar uma ferramenta, o próprio Tori responde ao `session/request_permission`: aprova tudo para os papéis que escrevem (plan, coder, seal, repair, fix) e só leituras, buscas e fetch para os papéis de leitura (o juiz, o diagnóstico, os jobs do setup). Não há configuração para isso. A rede de segurança é o gate e o Git, não os prompts. Veja [Segurança e privacidade](/docs/koi/security). Custo e tokens vêm do agente. Se ele não informa o uso, o cockpit mostra um traço. [Tori, o conector](/docs/architecture/tori) acompanha um turno passo a passo e lista o que o Tori aceita do protocolo.

Por padrão, cada turno ganha uma sessão nova, então o agente parte do que está no disco. A [economia de tokens](/docs/yokai/configuration#economia-de-tokens) reaproveita duas sessões por fase.

## Plan, Build, Seal

Uma fase se divide em três atos. O supervisor grava o status do cartão antes de cada ato, para que uma nova execução saiba onde retomar.

1. Plan (`planning`). Um turno de agente grava `.koi/run/phases/phase-02-<slug>.md`: o objetivo, uma lista "Explicitly out" e uma abordagem numerada. Depois o agente para, sem tocar no código. Se já existe um arquivo de fase para a P2, o Yokai pula esse ato.
2. Build (`building`). Um ciclo de turnos do coder, rodadas de sensores e turnos do juiz até a mudança convergir ou o orçamento de iterações acabar. [O ciclo de Build](/docs/architecture/build-loop) explica.
3. Seal (`sealing`). Um turno de agente registra no cartão o resultado verificado, marca como `done`, atualiza o `NOTES.md` e o Outcome do arquivo da fase, define o `nextAction` e faz um commit convencional com tudo o que a fase produziu.

<figure class="diagram" aria-labelledby="dg-acts-caption">
<figcaption id="dg-acts-caption">A fase termina na checagem do contrato</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-acts-caption">
<svg viewBox="0 0 560 200" width="560" height="200" role="img" aria-labelledby="dg-acts-title dg-acts-desc">
<title id="dg-acts-title">Plan, Build, Seal e a checagem do contrato</title>
<desc id="dg-acts-desc">Plan leva ao Build, o Build ao Seal e o Seal à checagem do contrato. Quando os quatro fatos do contrato conferem, o supervisor passa para a próxima fase. Quando o Build não converge, ou uma checagem falha, a fase vai para a recuperação, que pode conceder outro Build.</desc>
<defs><marker id="dg-acts-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="96" height="48" rx="4"/>
<text class="dg-label" x="48" y="48">Plan</text>
<path class="dg-line" d="M100 48H124" marker-end="url(#dg-acts-head)"/>
<rect class="dg-box" x="128" y="24" width="96" height="48" rx="4"/>
<text class="dg-label" x="176" y="48">Build</text>
<path class="dg-line" d="M228 48H252" marker-end="url(#dg-acts-head)"/>
<rect class="dg-box" x="256" y="24" width="96" height="48" rx="4"/>
<text class="dg-label" x="304" y="48">Seal</text>
<path class="dg-line" d="M356 48H380" marker-end="url(#dg-acts-head)"/>
<rect class="dg-box is-solid" x="384" y="24" width="176" height="48" rx="4"/>
<text class="dg-label is-reverse" x="472" y="48">Checagem do contrato</text>
<path class="dg-line" d="M520 76V132" marker-end="url(#dg-acts-head)"/>
<text class="dg-note is-end" x="504" y="104">tudo confere</text>
<rect class="dg-box" x="384" y="136" width="176" height="48" rx="4"/>
<text class="dg-label" x="472" y="160">Próxima fase</text>
<path class="dg-line is-dashed" d="M176 76V132" marker-start="url(#dg-acts-head)" marker-end="url(#dg-acts-head)"/>
<text class="dg-note is-start" x="192" y="104">não convergiu · novo Build</text>
<path class="dg-line is-dashed" d="M400 76V160H308" marker-end="url(#dg-acts-head)"/>
<text class="dg-note is-start" x="316" y="176">falha</text>
<rect class="dg-box" x="128" y="136" width="176" height="48" rx="4"/>
<text class="dg-label" x="216" y="160">Recuperação</text>
</svg>
</div>
</figure>

## O contrato

A mensagem do agente no fim do Seal não conta. Depois do Seal, o supervisor confere quatro fatos, nesta ordem:

1. O cartão avançou: o status da P2 é `done`.
2. Existe um commit novo: o `HEAD` mudou desde o começo da fase.
3. O gate está verde: todo script em `.koi/sensors/` sai com 0. Se o Seal deixou os arquivos do produto exatamente como o Build os verificou, o Yokai reaproveita o resultado verde do Build em vez de rodar os sensores de novo.
4. A árvore está limpa: nada que a fase tocou ficou sem commit. Arquivos que a própria rodada do gate reescreveu não contam.

Se os quatro fatos se confirmam, a fase está concluída e o supervisor segue. Se o cartão não avançou, o supervisor tenta a fase mais uma vez em uma execução nova. Uma segunda falha seguida é um travamento. Qualquer outra falha vai para a [recuperação](/docs/architecture/recovery), ou para a execução quando a recuperação está desligada.

O `done` do Seal é provisório. Se o gate fica vermelho depois do Seal, o supervisor reabre o cartão como `todo` e volta o `nextAction` para `/junji next`. Assim uma nova execução roda a fase de novo em vez de pulá-la. O commit do Seal fica no histórico. [Verificação no disco](/docs/architecture/verification) detalha o gate.

## Credenciais fora do commit

O koi não filtra segredos. Em vez disso, os prompts lembram os agentes, em quatro pontos de cada fase, de manter credenciais fora do commit. Cada camada olha só as mudanças desta fase, nunca o repositório inteiro nem o histórico, e só procura credenciais: tokens, chaves, senhas. Quando o comando `gitleaks` está no `PATH`, os agentes que rodam comandos o usam no modo redact, então o valor nunca aparece na saída; senão, eles mesmos leem o diff.

1. O coder cita um segredo pelo nome da variável, nunca pelo valor, e confere as próprias mudanças antes de terminar cada turno: as mudanças rastreadas em relação ao `HEAD` mais os arquivos novos que criou. Os turnos Fix e Repair seguem a mesma regra.
2. O juiz trata uma credencial numa linha que o diff adiciona, ou num arquivo novo, como achado bloqueante. Ele informa o arquivo, a linha e o tipo de segredo, nunca o valor, e o Build roda de novo.
3. O Seal confere só as mudanças preparadas para o commit (staged), antes de marcar qualquer coisa como `done`. Um arquivo que não deve ser versionado, como `.env` ou um arquivo de chave, fica fora do commit e vai para o `.gitignore`, e o commit segue. Um valor colado no código segura o commit: o Seal não faz commit, deixa o cartão em `sealing` e grava o achado (regra, arquivo, linha) no `FEEDBACK.md`.
4. A recuperação nunca faz commit por cima desse achado. O Repair o deixa onde está, e o Diagnose concede outro Build, orientado a remover o valor.

Quando o Seal segura um commit, o cartão não avança, então o contrato conta uma falha. O supervisor tenta o Seal mais uma vez, que segura de novo, e então o Diagnose da recuperação lê o `FEEDBACK.md` e manda a fase de volta ao Build. O Build concedido remove o valor, e o Seal seguinte faz o commit. Tudo isso é automático: a execução só para se os limites da recuperação forem atingidos (`--max-cost`, `--max-tokens`, uma interrupção ou `--guarded`) ou se a recuperação estiver desligada.

Isso é influência sobre um agente, não garantia. [Segurança e privacidade](/docs/koi/security#a-checagem-de-segredos-com-franqueza) diz o que ainda precisa de um scanner determinístico.

## Exemplo: o que a P2 deixa

Depois de uma execução limpa da P2:

- `git log -1` mostra um commit como `feat(storage): persist tasks and recover from invalid data`.
- O cartão da P2 tem `"status": "done"` e um resultado de uma linha. O `nextAction` continua `/junji next`, porque a P3 está `todo`.
- `.koi/run/phases/phase-02-persistence.md` tem uma seção Outcome.
- `.koi/run/ledger.jsonl` tem uma linha nova. Ela se parece com esta, com os hashes encurtados e alguns campos omitidos:

```json
{"phase":"P2","agent":"claude","model":"sonnet","tokens":131526,"cost_usd":0.41,"gate_passed":true,"advanced":true,"commit_made":true,"head_before":"07fe780…","head_after":"7e534a0…"}
```

- `.koi/run/FEEDBACK.md` sumiu. O Yokai o apaga antes do Seal quando o Build converge, então ele nunca entra em commit.

## Se a execução parar

Abra o mesmo checkout e rode `yokai`. O supervisor lê o status do cartão. Se a P2 estava em `building`, ele retoma o Build. Se estava em `sealing`, retoma o Seal. Um turno interrompido pode se religar à sessão do agente por meio de `.koi/run/live-session.json`.

## O que pode dar errado

- `phase P2 marked done but produced no commit`. O agente marcou o cartão, mas não fez commit. Com a recuperação ligada, o Repair faz o commit se o gate estiver verde.
- `gate red after phase P2 (sensor 30-test, ...)`. O Seal mudou código de produto, ou um teste é instável. O cartão volta para `todo`. Corrija a causa e inicie de novo.
- `phase P2 left uncommitted changes`. Uma saída de build ou uma pasta de dependências foi parar na árvore. O Repair a acrescenta ao `.gitignore` quando é claramente algo que pode ser gerado de novo.
- `phase P2 made no progress in 2 runs` depois que o Seal gravou `## Seal: possible secret` no `FEEDBACK.md`. O Seal segurou o commit por causa de uma credencial; a recuperação manda a fase de volta ao Build. Veja [Problemas na execução](/docs/yokai/troubleshooting).
- `phase P2 made no progress in 2 runs`. A fase travou. O turno Diagnose da recuperação lê a falha. Se não conseguir corrigir, use `/junji refine` para dividir a fase.
