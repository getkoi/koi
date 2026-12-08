Um agente de código diz “pronto” com a mesma confiança quando acertou e quando errou. O sensor troca essa palavra por uma prova.

## O que é um sensor

Um sensor é uma verificação que roda depois que o agente trabalha e responde se o resultado passou: os testes, o lint, a checagem de tipos. O par dele é o guia, que age antes. São as instruções e as convenções que o agente lê para acertar de primeira.

<figure class="diagram" aria-labelledby="dg-loop-caption">
<figcaption id="dg-loop-caption">O guia age antes, o sensor age depois</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-loop-caption">
<svg viewBox="0 0 560 136" width="560" height="136" role="img" aria-labelledby="dg-loop-title dg-loop-desc">
<title id="dg-loop-title">Guia, agente e sensor</title>
<desc id="dg-loop-desc">O guia orienta o agente antes do trabalho. Depois do trabalho, o sensor verifica o resultado. Se passou, a mudança está pronta. Se falhou, o erro volta para o agente, que corrige e tenta de novo.</desc>
<defs><marker id="dg-loop-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="96" height="48" rx="4"/>
<text class="dg-label" x="48" y="48">Guia</text>
<path class="dg-line" d="M100 48H140" marker-end="url(#dg-loop-head)"/>
<rect class="dg-box" x="144" y="24" width="96" height="48" rx="4"/>
<text class="dg-label" x="192" y="48">Agente</text>
<path class="dg-line" d="M244 48H284" marker-end="url(#dg-loop-head)"/>
<rect class="dg-box is-solid" x="288" y="24" width="96" height="48" rx="4"/>
<text class="dg-label is-reverse" x="336" y="48">Sensor</text>
<path class="dg-line" d="M388 48H460" marker-end="url(#dg-loop-head)"/>
<text class="dg-note" x="424" y="32">passou</text>
<rect class="dg-box" x="464" y="24" width="96" height="48" rx="4"/>
<text class="dg-label" x="512" y="48">Pronto</text>
<path class="dg-line is-dashed" d="M336 76V104H192V76" marker-end="url(#dg-loop-head)"/>
<text class="dg-note" x="264" y="120">falhou: o erro volta para o agente</text>
</svg>
</div>
</figure>

O guia aumenta a chance de acerto, e o sensor mostra se o acerto aconteceu. Quando não aconteceu, o erro volta para o agente, que corrige e tenta de novo.

O melhor sensor é determinístico: um script que dá a mesma resposta toda vez, em segundos. Um modelo que revisa o código também serve de sensor, mas custa mais e pode mudar de opinião a cada rodada.

Os nomes vêm do artigo [Harness engineering](https://martinfowler.com/articles/harness-engineering.html), de Birgitta Böckeler.

## O que você ganha

- O erro aparece cedo, minutos depois de ser escrito, e não na revisão do dia seguinte.
- O agente se corrige sozinho, porque a falha volta como um texto que ele lê e resolve.
- Você para de conferir. A prova é o código de saída de um script, então o relato do agente deixa de importar.

## Como usar no Koi

No Yokai, cada sensor é um script em `.koi/sensors/` que chama uma verificação que o projeto já tem:

```text
.koi/sensors/
  10-lint.sh
  20-typecheck.sh
  30-test.sh
```

O agente nunca roda esses scripts. Depois de cada turno, o próprio Yokai os executa e lê o código de saída, e por isso o agente não consegue relatar um sucesso que não teve.

<figure class="diagram" aria-labelledby="dg-seq-caption">
<figcaption id="dg-seq-caption">Quem roda o sensor é o Yokai</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-seq-caption">
<svg viewBox="0 0 560 288" width="560" height="288" role="img" aria-labelledby="dg-seq-title dg-seq-desc">
<title id="dg-seq-title">Uma iteração do Yokai, mensagem por mensagem</title>
<desc id="dg-seq-desc">O Yokai envia ao agente o plano da fase e os guias. O agente devolve a mudança no código. O Yokai roda os sensores, que respondem com o código de saída. Se algum falhou, o Yokai envia o erro ao agente em um novo turno. Se todos passaram, o Yokai pede a um turno de juiz que revise a mudança.</desc>
<defs><marker id="dg-seq-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box is-solid" x="0" y="8" width="144" height="48" rx="4"/>
<text class="dg-label is-reverse" x="72" y="32">Yokai</text>
<rect class="dg-box" x="208" y="8" width="144" height="48" rx="4"/>
<text class="dg-label" x="280" y="32">Agente</text>
<rect class="dg-box" x="416" y="8" width="144" height="48" rx="4"/>
<text class="dg-label" x="488" y="32">Sensores</text>
<path class="dg-line" d="M72 60V280"/>
<path class="dg-line" d="M280 60V280"/>
<path class="dg-line" d="M488 60V280"/>
<text class="dg-note" x="176" y="84">plano da fase + guias</text>
<path class="dg-line" d="M76 96H276" marker-end="url(#dg-seq-head)"/>
<text class="dg-note" x="176" y="116">mudança no código</text>
<path class="dg-line is-dashed" d="M276 128H76" marker-end="url(#dg-seq-head)"/>
<text class="dg-note" x="384" y="148">roda os scripts</text>
<path class="dg-line" d="M76 160H484" marker-end="url(#dg-seq-head)"/>
<text class="dg-note" x="384" y="180">código de saída</text>
<path class="dg-line is-dashed" d="M484 192H76" marker-end="url(#dg-seq-head)"/>
<text class="dg-note" x="176" y="212">falhou: novo turno</text>
<path class="dg-line" d="M76 224H276" marker-end="url(#dg-seq-head)"/>
<text class="dg-note" x="176" y="244">passou: turno do juiz</text>
<path class="dg-line" d="M76 256H276" marker-end="url(#dg-seq-head)"/>
</svg>
</div>
</figure>

Para começar:

1. Rode `yokai setup`. Na etapa Checks, ele propõe sensores a partir dos comandos do seu projeto.
2. Leia cada script e escolha Approve and test. O Yokai só salva os sensores se todos passarem.
3. Rode `yokai`. A cada turno os sensores rodam, e uma falha volta para o agente em `FEEDBACK.md`.

Os guias ficam em `build.guides`, no `.koi/yokai.yml`, e entram em todo turno. O juiz, que é um modelo, só revisa quando os sensores estão verdes: ele pode vetar uma mudança, mas nunca aprovar o que um sensor reprovou.

Um sensor só pega o que alguém escreveu como verificação. Quando uma fase falhar de um jeito que nenhum sensor pegou, escreva um sensor novo.

A documentação mostra [como escrever um sensor](/docs/yokai/sensors) e traz [receitas prontas](/receitas).
