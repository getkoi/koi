# Verificação no disco

Um agente pode dizer que uma fase terminou sem ter terminado. O Koi decide com comandos que saem com 0 ou não, um commit que existe ou não, e um cartão do quadro que diz done ou não.

Agentes relatam sucessos que não alcançaram. Eles pulam um teste que falha, esquecem de fazer commit ou dizem "todas as verificações passam" depois de rodar metade delas. O Koi não discute com o relato. Ele olha o repositório.

O Junji e o Yokai conferem a mesma barra de jeitos diferentes.

| | Como confere |
| --- | --- |
| Junji | O `next` roda cada comando de `CONTEXT.md › Verification bar`, na pasta indicada ali. Todo comando precisa sair com 0, ou a fase continua aberta |
| Yokai | Transforma a barra em scripts de sensor que uma pessoa revisa uma vez. Ele mesmo roda os scripts depois de cada turno do coder e de novo depois do Seal, e nunca pergunta ao agente se passaram |

Nenhuma das duas ferramentas afrouxa a barra para conseguir passar.

## A barra de verificação

O `/junji plan` grava a barra no `.koi/run/CONTEXT.md`. No Daylist, ela fica assim:

```text
## Verification bar
Run from the repository root. Every command must exit 0.
- npm run lint
- npm run typecheck
- npm run test
- npm run build
```

Essa é a definição de pronto de toda fase. O Junji não precisa de mais nada, então os scripts de sensor são opcionais quando você trabalha só com o Junji.

## Sensores e o gate

Um sensor é um script de shell em `.koi/sensors/`. Sair com 0 significa que passou. Um sensor chama um comando que o projeto já tem, e não inventa verificações próprias.

```bash
#!/usr/bin/env bash
set -euo pipefail
# Source: package.json scripts.test; covers unit tests.
exec npm run test
```

O gate é o resultado conjunto: verde só quando todos os sensores passam. O Yokai roda os scripts na ordem dos nomes (`10-lint.sh`, `20-typecheck.sh`, `30-test.sh`) e para na primeira falha. Sem nenhum script, a execução para antes do primeiro turno de agente.

[Sensores](/docs/yokai/sensors#regras-para-escrever-um-sensor) traz as regras para escrever um script, e as [receitas](/receitas) trazem scripts prontos.

## Revisão do gate

O Yokai não roda scripts que ninguém olhou. Você lê e aprova cada sensor no setup, e o Yokai só salva o gate se todos passarem no ambiente escolhido. Os passos estão em [Sensores](/docs/yokai/sensors#revisão).

A aprovação fica guardada como impressões digitais no `.koi/yokai.yml`:

```yaml
gate_review:
  version: 2
  bar_sha256: 3f1c…
  scripts:
    10-lint.sh: 9ab2…
    30-test.sh: 41de…
  environment_sha256: c07e…
```

O Yokai confere essas impressões de novo sempre que roda o gate.

| O que mudou | O que você precisa fazer |
| --- | --- |
| A barra de verificação, ou um sensor foi criado, editado ou removido | Revisar as verificações de novo no setup |
| O ambiente: host ou sandbox, a imagem, o Dockerfile, o script de setup | Rodar um novo teste rápido dos mesmos scripts |
| Outra seção do `CONTEXT.md` | Nada |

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

A ordem importa. Um cartão que não avançou ganha uma nova tentativa, e uma segunda falha é um travamento. Um commit que falta, um gate vermelho ou uma árvore suja vai para a [recuperação](/docs/architecture/recovery), ou para a execução. "Limpa" só conta os caminhos que já estavam sujos antes de o supervisor rodar o gate, então um teste que regrava um arquivo de cache não quebra o contrato.

## O que uma verificação que falha quer dizer

Um sensor vermelho é uma informação sobre o produto, não um setup quebrado. O Yokai mantém as verificações que falham como estão.

- O setup nunca afrouxa nem apaga uma verificação para ficar verde. Remover um sensor pede um motivo declarado, e falhar não é motivo. Os scripts trocados ou removidos ficam como cópias ocultas `.before-review-*`.
- Uma verificação exigida que o repositório não tem aparece como lacuna. Crie a verificação real como um trabalho à parte, muitas vezes em uma fase de bootstrap, e volte ao setup.
- Aprovar um gate que roda certo, mas está vermelho, registra a sua revisão. Isso não deixa nenhuma fase terminar.

## O que pode dar errado

| O que você vê | O que fazer |
| --- | --- |
| Toda fase para com o gate vermelho | Rode cada script à mão, por exemplo `bash .koi/sensors/30-test.sh`, e corrija a falha que ele mostrar |
| `gate review changed or missing` | Alguém editou a barra ou um script. Abra o `yokai setup` e revise as verificações de novo |
| Uma verificação passa na sua máquina e falha na sandbox | Falta na imagem uma ferramenta que o comando usa. Acrescente no `.koi/Dockerfile.sandbox`, monte a imagem e rode a revisão rápida de novo |
| O agente editou um sensor para ele passar | Os prompts proíbem mudar a barra, os sensores e os dados da revisão, e a conferência das impressões pega a edição no gate |
