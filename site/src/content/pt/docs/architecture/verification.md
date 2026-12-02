# Verificação no disco

Um agente pode dizer que uma fase terminou quando ela não terminou. O Koi decide com comandos que saem com 0 ou não, um commit que existe ou não e um cartão no quadro que diz done ou não.

## Por que não confiar no agente

Agentes relatam sucessos que não tiveram. Pulam um teste que falha, esquecem o commit ou dizem "todas as verificações passam" depois de rodar metade delas. O Koi não discute o relato. Ele olha o repositório.

O Junji e o Yokai conferem a mesma barra de jeitos diferentes.

- O `next` do Junji roda cada comando listado em `CONTEXT.md › Verification bar`, na pasta indicada ali. Todos precisam sair com 0. Se um falha, a fase fica aberta. A barra nunca é afrouxada para passar.
- O Yokai transforma essa barra em scripts de sensor que uma pessoa revisa uma vez. Depois ele mesmo os roda após cada turno do coder e de novo após o Seal. Ele nunca pergunta ao agente se as verificações passaram.

## A barra de verificação

`/junji plan` grava a barra em `.koi/run/CONTEXT.md`. No Daylist, ela fica assim:

```text
## Verification bar
Run from the repository root. Every command must exit 0.
- npm run lint
- npm run typecheck
- npm run test
- npm run build
```

Essa é a definição de pronto do método para toda fase. O Junji não precisa de mais nada. Os scripts de sensor são opcionais quando você trabalha só com o Junji.

## Sensores e o gate

Um sensor é um script de shell em `.koi/sensors/`. Saída 0 quer dizer que passou. Um sensor chama um comando que o projeto já tem. Ele não inventa asserções próprias.

```bash
#!/usr/bin/env bash
set -euo pipefail
# Origem: scripts.test do package.json; cobre os testes unitários.
exec npm run test
```

O gate é o resultado de todos juntos: verde só quando todos os sensores passam. O Yokai roda os scripts na ordem dos nomes (`10-lint.sh`, `20-typecheck.sh`, `30-test.sh`) e para na primeira falha. Se não há nenhum script, a execução para antes do primeiro turno de agente.

## Revisão do gate

O Yokai não roda scripts que ninguém olhou. Durante o setup, ele propõe sensores a partir da barra, do CI e dos scripts do pacote, ou abre os que você já tem. Você lê cada script e escolhe Approve and test. O Yokai roda cópias temporárias no ambiente escolhido (host ou sandbox) e só salva o gate inteiro se todas as verificações passarem.

A aprovação fica guardada como impressões digitais em `.koi/yokai.yml`:

```yaml
gate_review:
  version: 2
  bar_sha256: 3f1c…
  scripts:
    10-lint.sh: 9ab2…
    30-test.sh: 41de…
  environment_sha256: c07e…
```

O Yokai confere essas impressões digitais de novo quando roda o gate. Editar a barra de verificação, ou acrescentar, editar ou remover um sensor, invalida a revisão e manda você de volta ao setup. Mudar o ambiente (host ou sandbox, a imagem, o Dockerfile, o hook de preparação) pede um novo teste de fumaça dos mesmos scripts, não scripts novos. Edições em outras seções do `CONTEXT.md` não invalidam nada.

## O que fecha uma fase

Depois do Seal, o supervisor confere o contrato. Os quatro fatos precisam se confirmar.

<figure class="diagram" aria-labelledby="dg-contract-caption">
<figcaption id="dg-contract-caption">Quatro fatos, nenhuma opinião</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-contract-caption">
<svg viewBox="0 0 560 328" width="560" height="328" role="img" aria-labelledby="dg-contract-title dg-contract-desc">
<title id="dg-contract-title">A checagem do contrato lê quatro fatos do repositório</title>
<desc id="dg-contract-desc">Quatro fatos alimentam a checagem do contrato: o cartão está marcado como done, existe um commit novo, o gate está verde e a árvore está limpa. Quando os quatro conferem, a fase avança. O relato do próprio agente nunca conta como prova.</desc>
<defs><marker id="dg-contract-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="176" height="48" rx="4"/>
<text class="dg-label" x="88" y="48">Cartão marcado done</text>
<rect class="dg-box" x="0" y="104" width="176" height="48" rx="4"/>
<text class="dg-label" x="88" y="128">Commit novo</text>
<rect class="dg-box" x="0" y="184" width="176" height="48" rx="4"/>
<text class="dg-label" x="88" y="208">Gate verde</text>
<rect class="dg-box" x="0" y="264" width="176" height="48" rx="4"/>
<text class="dg-label" x="88" y="288">Árvore limpa</text>
<path class="dg-line" d="M180 48H264V288H180"/>
<path class="dg-line" d="M180 128H264"/>
<path class="dg-line" d="M180 208H264"/>
<path class="dg-line" d="M264 168H348" marker-end="url(#dg-contract-head)"/>
<rect class="dg-box is-solid" x="352" y="144" width="208" height="48" rx="4"/>
<text class="dg-label is-reverse" x="456" y="168">Checagem do contrato</text>
<rect class="dg-box" x="352" y="24" width="208" height="48" rx="4"/>
<text class="dg-label" x="456" y="48">Relato do agente</text>
<text class="dg-note" x="456" y="96">nunca conta como prova</text>
<path class="dg-line" d="M456 196V260" marker-end="url(#dg-contract-head)"/>
<text class="dg-note is-start" x="472" y="228">tudo confere</text>
<rect class="dg-box" x="352" y="264" width="208" height="48" rx="4"/>
<text class="dg-label" x="456" y="288">Avança</text>
</svg>
</div>
</figure>

A ordem importa. Um cartão que não avançou é tentado mais uma vez. Uma segunda falha é um travamento. Um commit que falta, um gate vermelho ou uma árvore suja vão para a recuperação ou param a execução. "Limpa" só considera caminhos que já estavam sujos antes de o supervisor rodar o gate, então um teste que reescreve um arquivo de cache não quebra o contrato.

## O que uma verificação que falha quer dizer

Um sensor vermelho é informação sobre o produto, não um setup quebrado. O Yokai mantém as verificações que falham como estão.

- O setup nunca afrouxa nem apaga uma verificação para conseguir um resultado verde. Remover um sensor pede um motivo declarado, e falhar não é motivo. Scripts substituídos ou removidos ficam como backups ocultos `.before-review-*`.
- Uma verificação obrigatória que o repositório não tem aparece como lacuna. Acrescente a verificação real como um trabalho separado, muitas vezes uma fase de bootstrap, e volte ao setup.
- Aprovar um gate que roda certo, mas está vermelho, registra a sua revisão. Isso não deixa a prontidão verde e não permite que nenhuma fase termine.

## Regras para scripts de sensor

- Rode na raiz do repositório. O Yokai define a pasta de trabalho. Não a calcule a partir de `$0` ou `BASH_SOURCE`, porque as cópias temporárias ficam em outro lugar.
- Observe e falhe. Um sensor não pode instalar dependências, baixar bancos de dados, corrigir código, atualizar snapshots, fazer commit ou push.
- Uma preocupação por script. Use prefixos numéricos quando a ordem importa.
- Cuidado com o shell. O macOS vem com o Bash 3.2, que não tem `${value,,}` nem arrays associativos.
- Não crie um sensor de árvore limpa. O contrato já confere a árvore, e o Build a deixa suja entre os turnos de forma legítima.

## O que pode dar errado

- Toda fase para com o gate vermelho. Rode cada script manualmente, por exemplo `bash .koi/sensors/30-test.sh`, e corrija a falha que ele mostrar.
- `gate review changed or missing`. Alguém editou a barra ou um script. Abra o `yokai setup` e revise as verificações de novo.
- Uma verificação passa na sua máquina e falha na sandbox. Falta na imagem uma ferramenta de que o comando precisa. Acrescente-a ao `.koi/Dockerfile.sandbox`, refaça o build e rode a revisão de fumaça de novo.
- O agente editou um sensor para fazê-lo passar. Os prompts de turno proíbem mudar a barra, os sensores ou os metadados de revisão durante o trabalho sem supervisão, e a checagem de impressões digitais pega a edição no gate.

Veja [Sensores](/docs/yokai/sensors) para escrever scripts e a [biblioteca de receitas](/receitas) para exemplos.
