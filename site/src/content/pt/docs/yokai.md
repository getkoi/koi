# Yokai

O Yokai executa as fases que o Junji preparou, uma por vez, por meio de um agente de código. Ele confere cada resultado no disco e só avança quando as verificações passam e o trabalho está em commit.

<figure class="harvest-figure">
<figcaption>Quem faz o quê em uma fase</figcaption>
<ol class="harvest-path">
<li><strong>Você prepara</strong><span>Revise as verificações que o Yokai vai rodar e o tier de modelo de cada fase.</span></li>
<li><strong>O agente trabalha</strong><span>O Yokai envia a fase ao agente, que a planeja, altera o código e faz o commit.</span></li>
<li><strong>O Yokai verifica</strong><span>Ele mesmo roda as verificações e lê o quadro e o Git. Uma verificação que falha mantém a fase aberta.</span></li>
</ol>
</figure>

<Clip name="yokai-setup" />

## Quando usar

Use o Yokai quando o plano estiver revisado, as fases estiverem no quadro e você quiser que elas rodem sozinhas em um terminal, em um servidor ou no CI. Ele serve para execuções durante a noite, migrações longas e jobs de CI.

Quando precisa de você, ele para e mostra o motivo: uma fase com aprovação, uma parada ou o fim do quadro.

Para uma única fase que você quer acompanhar de perto, o `/junji next` no agente é mais simples, e o `/junji goal` executa várias no chat. [Rodar sozinho](/docs/koi/autonomous) compara os dois.

O Yokai é um programa em Rust, o comando `yokai`. Ele não precisa da skill Junji instalada, porque lê os arquivos que o Junji escreveu.

## O que o Yokai acrescenta ao Junji

O Junji sozinho usa um agente, e esse mesmo agente escreve o código e roda as verificações. O Yokai separa esses papéis:

| Vantagem | Na prática |
| --- | --- |
| Vários agentes e modelos | O Yokai fala com os agentes por ACP: Claude Code, Codex, Cursor CLI, OpenCode, Google Antigravity e outros do [registry](/docs/koi/agent-registry). Cada fase e cada papel usa o par que você escolher, então você distribui custo e habilidade: um modelo barato nas fases mecânicas, um forte nas difíceis |
| Juiz depois do coder | Um segundo turno, somente leitura, revisa cada mudança. O que ele bloqueia volta ao coder na iteração seguinte, antes do commit |
| Guias antes, sensores depois | Os mesmos guias entram em todo turno do coder, antes de ele agir. Depois, os sensores decidem se a fase passou: são scripts revisados que o próprio Yokai roda, então o agente não consegue relatar um sucesso que não teve |
| Recuperação | Falhas de registro, como um commit esquecido, são corrigidas sozinhas. Nas outras, um turno diagnostica a causa antes de a execução parar |
| Limites | Teto de custo, de tokens e de iterações por execução |
| Fora do chat | Roda em um terminal, em um servidor ou no CI, e pode usar uma sandbox Linux criada a partir de um Dockerfile do seu repositório |

[Agentes e modelos](/docs/yokai/models) mostra como dividir os tiers. [Como o Yokai executa uma fase](/docs/architecture/phases) explica o mecanismo.

## Por onde começar

O Yokai executa um quadro que o Junji já preparou com `begin`, `plan` e `refine`.

- [Instale o Yokai](/docs/koi/install#3-rode-o-koi-setup) ao lado da skill Junji.
- [Prepare o projeto](/docs/yokai/preparation) escolhendo o agente e o modelo e revisando as verificações e os tiers das fases.
- [Execute as fases](/docs/yokai/run): comece uma execução, defina os limites e continue depois de uma parada.
- [Passo a passo: um projeto novo](/docs/koi/greenfield) faz tudo isso em um app pequeno, a partir de um repositório vazio.
- [Diagnóstico da execução](/docs/yokai/troubleshooting) explica as mensagens que param uma execução.
- [Passar uma tarefa a outro agente](/docs/yokai/turn) envia um prompt a outro agente, fora de qualquer execução.
- [Deixar um agente cuidar das paradas](/docs/yokai/steer) coloca seu agente de código na frente de uma execução headless.

## Próximas cartas

- [![](/art/verbs/refine-card.webp) refine · Preparar o quadro](/docs/junji/refine)
- [![](/art/verbs/review-card.webp) review · Revisar a mudança pronta](/docs/junji/review)
