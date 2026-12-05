# Junji

O Junji é uma skill para o seu agente de código. Ele planeja uma mudança com você, divide em fases e executa uma fase por vez até as verificações passarem e o commit ser feito. O plano e o progresso ficam no seu repositório.

## O que é

O Junji é a parte de método do Koi: uma skill com doze verbos que o agente carrega quando você digita `/junji`. Ele não precisa de programa nem de configuração. Tudo o que descobre sobre o projeto ele grava em `.koi/run/`, para que cada fase comece do zero, numa sessão nova ou com outro agente. É isso que permite às fases rodarem sozinhas.

Use para trabalhos que não cabem em um chat: uma migração, um port, uma refatoração grande, um app novo.

## Experimente

Instale a CLI `koi` ([Instalação](/docs/koi/install)) e deixe que ela adicione a skill ao seu agente:

```sh
koi setup
```

`npx skills add getkoi/koi --skill junji` também funciona. No Claude Code, você também pode instalar como plugin: `/plugin marketplace add getkoi/koi` e depois `/plugin install junji@getkoi`. Os comandos de quadro da skill são `koi board status` e `koi board move`, da CLI `koi` que acompanha o `koi setup`. Quando falta o `koi`, o agente pede que você o instale e só edita o quadro à mão se você recusar.

Abra o agente na raiz do repositório e comece:

```text
/junji begin
/junji plan Quero resolver [problema]. A mudança está pronta quando [resultado esperado].
```

<figure class="harvest-figure">
<figcaption>Do plano à entrega</figcaption>
<ol class="harvest-path">
<li><strong>Dividir</strong><span><a href="/docs/junji/refine"><code>refine</code></a> divide o plano em fases, cada uma com um resultado que dá para conferir.</span></li>
<li><strong>Implementar</strong><span><a href="/docs/junji/next"><code>next</code></a> executa uma fase, roda as verificações e faz o commit.</span></li>
<li><strong>Encerrar</strong><span>Teste a mudança. Acrescente trabalho com <a href="/docs/junji/iterate"><code>iterate</code></a>, ou encerre a execução com <a href="/docs/junji/consolidate"><code>consolidate</code></a>.</span></li>
</ol>
</figure>

## As regras que ele segue

- Uma fase por `next`. Ele nunca começa a fase seguinte.
- Todo comando da barra de verificação precisa passar. A barra nunca é afrouxada para conseguir passar.
- Fases com aprovação esperam a sua autorização explícita.
- As diretrizes permanentes em `CONTEXT.md`, como "faça commit local, nunca faça push", são seguidas à risca.
- O `consolidate` nunca roda sem uma pessoa pedir.

As cartas abaixo cobrem todos os verbos. [Tutorial: uma execução completa do Junji](/docs/junji/guide) usa oito deles em uma mudança. [Trabalho entre sessões](/docs/architecture/sessions) explica os arquivos. Para executar fases preparadas sem supervisão, acrescente o [Yokai](/docs/yokai).

## Próximas cartas

- [![](/art/verbs/begin-card.webp) begin · Começar no seu repositório](/docs/junji/begin)
- [![](/art/verbs/plan-card.webp) plan · Descrever a mudança](/docs/junji/plan)
