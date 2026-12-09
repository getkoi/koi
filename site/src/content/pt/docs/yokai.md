# Yokai

O Yokai executa as fases que o Junji preparou, uma por vez, por meio de um agente de código. Ele confere cada resultado no disco e só avança quando as verificações passam e o trabalho está em commit.

O Yokai é o comando `yokai`, um programa em Rust que executa um quadro já preparado sem você por perto. Você revisa as verificações uma vez. Depois disso, o Yokai envia cada fase ao seu agente de código, roda as verificações por conta própria e só para quando precisa de você.

<figure class="diagram" aria-labelledby="dg-yokai-caption">
<figcaption id="dg-yokai-caption">Uma execução, do setup à próxima fase</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-yokai-caption">
<svg viewBox="0 0 560 192" width="560" height="192" role="img" aria-labelledby="dg-yokai-title dg-yokai-desc">
<title id="dg-yokai-title">Como uma execução do Yokai anda</title>
<desc id="dg-yokai-desc">Você prepara o projeto uma vez. O Yokai roda uma fase e confere o resultado no disco. Se as verificações passam, ele roda a próxima fase. Em uma parada, ou no fim do quadro, ele para e você decide. Quando você roda de novo, a execução continua.</desc>
<defs><marker id="dg-yokai-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="48" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="72">Você prepara</text>
<path class="dg-line" d="M164 72H196" marker-end="url(#dg-yokai-head)"/>
<rect class="dg-box is-solid" x="200" y="48" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="72">Yokai roda uma fase</text>
<path class="dg-line" d="M364 72H396" marker-end="url(#dg-yokai-head)"/>
<rect class="dg-box" x="400" y="48" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="72">Confere no disco</text>
<path class="dg-line" d="M480 44V24H280V44" marker-end="url(#dg-yokai-head)"/>
<text class="dg-note" x="380" y="10">passou: próxima fase</text>
<path class="dg-line" d="M480 100V132" marker-end="url(#dg-yokai-head)"/>
<text class="dg-note is-end" x="468" y="116">parada ou fim do quadro</text>
<rect class="dg-box" x="400" y="136" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="160">Você decide</text>
<path class="dg-line" d="M396 160H280V100" marker-end="url(#dg-yokai-head)"/>
<text class="dg-note" x="338" y="176">rode de novo</text>
</svg>
</div>
</figure>

<Clip name="yokai-setup" />

## Quando usar

Use o Yokai quando o plano está revisado, as fases estão no quadro e você quer que elas rodem sozinhas: durante a noite, em uma migração longa ou no CI.

| Você quer | Use |
| --- | --- |
| Uma fase, acompanhada de perto | `/junji next` no seu agente |
| Várias fases, dentro do chat | `/junji goal` |
| O quadro inteiro, fora do chat | `yokai` |

[Execução autônoma](/docs/koi/autonomous) compara as duas últimas. O Yokai não precisa da skill do Junji instalada, porque lê os arquivos que o Junji gravou.

## O que o Yokai acrescenta ao Junji

Só com o Junji, um único agente escreve o código e roda as verificações. O Yokai separa esses papéis.

| Vantagem | Na prática |
| --- | --- |
| Vários agentes e modelos | O Yokai conversa com os agentes por ACP: Claude Code, Codex, Cursor CLI, OpenCode, Google Antigravity e outros do [registry](/docs/koi/agents#os-agentes-testados). Cada fase e cada papel pode usar um par diferente, então um modelo barato faz as fases mecânicas e um forte faz as difíceis |
| Um juiz depois do coder | Um segundo turno, somente leitura, revisa cada mudança. O que ele bloqueia volta ao coder antes do commit |
| Guias antes, sensores depois | Os mesmos guias entram em todo turno do coder. Depois, os sensores decidem se a fase passou. Eles são scripts revisados que o próprio Yokai roda, então o agente não consegue relatar uma aprovação que não teve |
| Recuperação | Falhas de registro, como um commit esquecido, são consertadas sozinhas. Nas outras, um turno diagnostica a causa antes de a execução parar |
| Limites | Um teto de custo, de tokens e de iterações |
| Fora do chat | Roda em um terminal, em um servidor ou no CI, e pode usar uma sandbox Linux montada a partir de um Dockerfile do seu repositório |

[Como uma fase roda](/docs/architecture/phases) explica o mecanismo por trás dessa tabela.

## Leia nesta ordem

O Yokai executa um quadro que o Junji já preparou com `begin`, `plan` e `refine`. A [instalação](/docs/koi/install#3-rode-o-koi-setup) põe o Yokai ao lado da skill do Junji.

| Etapa | Página | O que você encontra |
| --- | --- | --- |
| Preparar | [Preparar um projeto](/docs/yokai/preparation) | O assistente de setup, etapa por etapa |
| | [Agentes e modelos](/docs/yokai/models) | Um modelo para cada tier |
| | [Sensores](/docs/yokai/sensors) | As verificações que decidem cada fase |
| | [Sandboxes](/docs/yokai/sandbox) | Uma VM Linux opcional para o agente e as verificações |
| Executar | [Rodar as fases](/docs/yokai/run) | Iniciar, limitar, parar e continuar uma execução |
| | [Cockpit](/docs/yokai/tui) | O que o cockpit mostra, e todas as teclas |
| | [Conduzir com um agente](/docs/yokai/steer) | O seu agente à frente de uma execução headless |
| Consultar | [Configurar o Yokai](/docs/yokai/configuration) | Cada configuração e o padrão dela |
| | [Comandos do Yokai](/docs/yokai/cli) | Cada subcomando, flag e código de parada |
| | [Problemas na execução](/docs/yokai/troubleshooting) | As mensagens que param uma execução |

[Um projeto do zero](/guias/new-project) faz tudo isso em um app pequeno. [Delegar a outro agente](/guias/another-agent) é uma ferramenta à parte: um prompt para outro agente, fora de qualquer execução.

## Próximas cartas

- [![](/art/verbs/refine-card.webp) refine · Preparar o quadro](/docs/junji/refine)
- [![](/art/verbs/review-card.webp) review · Inspecionar a mudança concluída](/docs/junji/review)
