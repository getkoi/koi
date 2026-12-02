# Arquivos do projeto

Se alguém passar uma tarefa pela metade para você, comece por `.koi/run/BOARD.json`. O quadro indica a fase em andamento. No arquivo da fase está o último resultado. Em `CONTEXT.md`, você encontra o comando para conferir por conta própria.

## Dentro da pasta

A pasta `run/` acompanha o trabalho atual. Um nível acima ficam os arquivos que o projeto pode reaproveitar em trabalhos futuros.

<figure class="diagram" aria-labelledby="dg-files-caption">
<figcaption id="dg-files-caption">O que fica e o que sai</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-files-caption">
<svg viewBox="0 0 560 344" width="560" height="344" role="img" aria-labelledby="dg-files-title dg-files-desc">
<title id="dg-files-title">A pasta do projeto contém a pasta de trabalho</title>
<desc id="dg-files-desc">A pasta do projeto .koi/ é mantida entre um trabalho e outro. Ela guarda yokai.yml, a pasta sensors e o Dockerfile.sandbox. Dentro dela, a pasta de trabalho run/ é removida pelo consolidate. A pasta de trabalho guarda CONTEXT.md e o plano, BOARD.json com NOTES.md e a pasta phases, e os registros de ledger e sessões do Yokai.</desc>
<rect class="dg-box is-group" x="0" y="8" width="560" height="320" rx="4"/>
<text class="dg-note is-start" x="16" y="32">.koi/ · pasta do projeto, mantida</text>
<rect class="dg-box" x="16" y="88" width="200" height="48" rx="4"/>
<text class="dg-label" x="116" y="112">yokai.yml</text>
<rect class="dg-box" x="16" y="168" width="200" height="48" rx="4"/>
<text class="dg-label" x="116" y="192">sensors/*.sh</text>
<rect class="dg-box" x="16" y="248" width="200" height="48" rx="4"/>
<text class="dg-label" x="116" y="272">Dockerfile.sandbox</text>
<rect class="dg-box is-group" x="248" y="48" width="296" height="264" rx="4"/>
<text class="dg-note is-start" x="264" y="72">run/ · removida no consolidate</text>
<rect class="dg-box" x="264" y="88" width="264" height="48" rx="4"/>
<text class="dg-label" x="396" y="112">CONTEXT.md · PLAN.md</text>
<rect class="dg-box" x="264" y="168" width="264" height="48" rx="4"/>
<text class="dg-label" x="396" y="192">BOARD.json · NOTES.md · phases/</text>
<rect class="dg-box" x="264" y="248" width="264" height="48" rx="4"/>
<text class="dg-label" x="396" y="272">ledger.jsonl · sessions.jsonl</text>
</svg>
</div>
</figure>

```text
.koi/
  yokai.yml           configurações reutilizáveis, se usar Yokai
  sensors/            scripts de verificação
  Dockerfile.sandbox  receita opcional de imagem
  run/
    CONTEXT.md        fatos, comandos e instruções para este trabalho
    PLAN.md           estratégia (ou PLAN.html)
    METHOD.md         protocolo de execução
    BOARD.json        fases e próxima ação
    NOTES.md          notas para quem continuar
    phases/           planos e resultados de cada fase
```

## Ao concluir

Depois que você aceita o resultado, `/junji consolidate` registra a entrega no repositório e remove a pasta `run/`. Os sensores, a configuração do Yokai e a receita de imagem continuam disponíveis para o próximo trabalho.

Veja [como configurar o projeto](/docs/koi/configuration) para definir testes obrigatórios e instruções que todo agente deve seguir.

## Próximas cartas

- [![](/art/verbs/begin-card.webp) begin · Preparar os arquivos](/docs/junji/begin)
- [![](/art/verbs/consolidate-card.webp) consolidate · Ver o que fica depois da entrega](/docs/junji/consolidate)
