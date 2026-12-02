# Como o Yokai funciona

Quando você roda `yokai --once`, o Yokai pega uma fase do plano, chama um agente para alterar o código e verifica se pode dar a fase por concluída. Veja o caminho dessa chamada, do quadro no repositório até o commit.

## Quem faz o quê

Imagine uma fase que precisa incluir a segunda página de pedidos em uma exportação. O Junji já registrou o que precisa mudar. Ao iniciar a execução, o supervisor do Yokai lê o quadro em `.koi/run/BOARD.json`, confere se a fase está pronta e usa a configuração para escolher o agente e o modelo.

<figure class="architecture-map harvest-figure">
<figcaption>Quem conversa com quem</figcaption>
<ol class="harvest-path two-way">
<li><strong>Supervisor do Yokai</strong><span>Escolhe a fase, pede uma ação e acompanha o resultado.</span></li>
<li><strong>Tori · ACP</strong><span>Abre a sessão, envia as instruções e devolve os eventos ao supervisor.</span></li>
<li><strong>Agente de código</strong><span>Lê os arquivos do projeto, usa suas ferramentas e altera a consulta de pedidos.</span></li>
</ol>
</figure>

O repositório é o ponto de encontro. O agente trabalha no código e o Yokai examina os arquivos, o histórico do Git e os resultados dos testes. A execução pode acontecer na máquina local ou em uma [sandbox](/docs/yokai/sandbox).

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

## Como funciona o ACP

**Agent Client Protocol (ACP)** é o protocolo que o Tori, o cliente ACP do Koi, usa para conversar com diferentes agentes. Para Claude e Codex, ele inicia um adaptador. Cursor e OpenCode oferecem seus próprios servidores ACP, iniciados com `cursor-agent acp` e `opencode acp`. Nos dois casos, a troca de mensagens acontece pela entrada e saída padrão do processo.

<figure class="architecture-map harvest-figure">
<figcaption>Uma chamada, da conexão à resposta</figcaption>
<ol class="harvest-path">
<li><strong>initialize</strong><span>Cliente e agente negociam a versão e os recursos disponíveis.</span></li>
<li><strong>session/new</strong><span>Abre uma sessão no diretório do projeto. Uma retomada pode usar session/resume ou session/load.</span></li>
<li><strong>session/prompt</strong><span>Envia a tarefa. Durante o trabalho, session/update informa o progresso.</span></li>
</ol>
</figure>

Se uma ferramenta pedir permissão, o Tori responde a `session/request_permission` conforme a política da execução. A aprovação humana de uma fase acontece antes de ela começar e é configurada separadamente. O registro de custo e tokens também depende do agente: esses números só estão disponíveis quando ele informa o uso. Veja [configuração](/docs/yokai/configuration) e [escolha de modelos](/docs/yokai/models).

## O caminho de uma fase

<figure class="architecture-map harvest-figure">
<figcaption>Da tarefa ao commit</figcaption>
<ol class="harvest-path">
<li><strong>Plan</strong><span>O agente descreve como vai implementar e verificar esta fase. O plano fica em disco.</span></li>
<li><strong>Build</strong><span>O agente implementa. O Yokai executa os sensores e reúne o que precisa de correção.</span></li>
<li><strong>Seal</strong><span>Com as verificações aprovadas, o agente atualiza o quadro e registra a mudança em um commit.</span></li>
</ol>
</figure>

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

No exemplo dos pedidos, um sensor pode testar uma consulta que devolve duas páginas. Se a exportação contiver apenas a primeira, o Yokai registra a falha em `.koi/run/FEEDBACK.md`. Enquanto houver tentativas disponíveis, o agente recebe esse resultado para corrigir a consulta. Quando a revisão por outro agente está ativa, um problema apontado como impeditivo também precisa ser resolvido.

Depois de Seal, o supervisor confere se a fase consta como concluída, se há um commit que comprova a mudança, se os sensores passaram e se a árvore de trabalho está limpa. Só então pode avançar. Se a fase não fechar, o Yokai pode iniciar a [recuperação](/docs/architecture/recovery) ou parar para que você intervenha.

## Se a execução parar

Abra o mesmo repositório e rode `yokai`. O supervisor consulta o estado salvo para decidir de onde retomar. Por exemplo, se a implementação já passou e a fase parou em Seal, ele retoma o fechamento. Para entender o que aconteceu em uma chamada específica, consulte `.koi/run/sessions.jsonl`. O quadro e o commit mostram se a fase inteira terminou. Veja [como executar e retomar fases](/docs/yokai/run).
