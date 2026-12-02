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

No exemplo dos pedidos, um sensor pode testar uma consulta que devolve duas páginas. Se a exportação contiver apenas a primeira, o Yokai registra a falha em `.koi/run/FEEDBACK.md`. Enquanto houver tentativas disponíveis, o agente recebe esse resultado para corrigir a consulta. Quando a revisão por outro agente está ativa, um problema apontado como impeditivo também precisa ser resolvido.

Depois de Seal, o supervisor confere se a fase consta como concluída, se há um commit que comprova a mudança, se os sensores passaram e se a árvore de trabalho está limpa. Só então pode avançar. Se a fase não fechar, o Yokai pode iniciar a [recuperação](/docs/yokai/recovery) ou parar para que você intervenha.

## Se a execução parar

Abra o mesmo repositório e rode `yokai`. O supervisor consulta o estado salvo para decidir de onde retomar. Por exemplo, se a implementação já passou e a fase parou em Seal, ele retoma o fechamento. Para entender o que aconteceu em uma chamada específica, consulte `.koi/run/sessions.jsonl`. O quadro e o commit mostram se a fase inteira terminou. Veja [como executar e retomar fases](/docs/yokai/run).
