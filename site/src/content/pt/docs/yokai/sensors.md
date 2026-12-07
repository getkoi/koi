# Sensores

Um sensor é um script de shell que roda uma verificação do projeto. O Yokai os roda depois de cada turno do coder e depois do Seal, para na primeira falha e diz qual script falhou.

## O que é um sensor

Um sensor é um script em `.koi/sensors/` que chama uma verificação que o projeto já tem, como `npm run test` ou `cargo clippy`. Saída 0 quer dizer que passou. Juntos, os sensores formam o gate, que só fica verde quando todos passam.

Os sensores são opcionais quando você usa só o Junji. O Junji roda direto os comandos de `CONTEXT.md › Verification bar`. O Yokai precisa de sensores revisados antes de executar qualquer fase. [Verificação no disco](/docs/architecture/verification) explica por quê.

## Exemplo

Um projeto Node com lint, checagem de tipos e testes:

```text
.koi/sensors/
  10-lint.sh
  20-typecheck.sh
  30-test.sh
```

```bash
#!/usr/bin/env bash
set -euo pipefail
# Origem: scripts.test do package.json; cobre os testes unitários.
exec npm run test
```

Rode um deles você mesmo na raiz do repositório, do jeito que o Yokai faz:

```bash
bash .koi/sensors/30-test.sh
```

A [biblioteca de receitas](/receitas) tem scripts para stacks comuns.

## Como o Yokai os roda

- Na raiz do repositório, na ordem dos nomes de arquivo. Os prefixos numéricos definem a ordem.
- Durante uma execução, para na primeira falha: a primeira saída diferente de zero interrompe o gate e é registrada como `failed_sensor`, o nome do arquivo sem `.sh`.
- Cada script tem um limite de tempo, `sensor_timeout_secs` (900 segundos por padrão).
- Se `.koi/sensors/` não tem scripts, a execução para antes do primeiro turno de agente.
- Na revisão de fumaça do setup, o Yokai roda todos os scripts mesmo depois de uma falha, para você ver todos os resultados de uma vez.

## Revisão

Os sensores são revisados na etapa Checks do `yokai setup`. [Preparar um projeto](/docs/yokai/preparation) mostra o passo a passo.

- Um sensor proposto mostra o comando de origem, o que ele cobre, a pasta em que roda e os pré-requisitos. As propostas vêm da barra de verificação, das instruções do repositório, dos arquivos de CI e dos scripts do pacote.
- Remover um sensor existente pede um motivo declarado. Falhar não é motivo.
- Approve and test roda cópias temporárias no ambiente escolhido. Só quando todas as verificações passam o Yokai salva o gate inteiro e registra impressões digitais em `gate_review`, no `.koi/yokai.yml`.
- Um defeito do script (sintaxe errada, pasta errada, ferramenta faltando) volta para uma nova proposta. Uma falha real do produto fica como está.

Scripts substituídos ou removidos ficam na pasta como backups ocultos `.before-review-*`. O Yokai não os roda.

Editar a barra de verificação ou qualquer sensor invalida a revisão. [Verificação no disco](/docs/architecture/verification#revisão-do-gate) lista todos os casos.

## Regras para escrever um sensor

- Chame um comando que existe. Não invente asserções com `grep` ou programas de teste embutidos, e nunca escreva um script que sempre passa. Uma verificação que falta é uma lacuna a corrigir no projeto.
- Confie na pasta de trabalho que o Yokai define. Não calcule a raiz a partir de `$0` ou `BASH_SOURCE`, porque as cópias temporárias ficam em outro caminho. Use `cd subprojeto` só quando o comando precisar.
- Observe, não mude. Nada de instalar dependências, baixar bancos de dados, corrigir automaticamente, regravar snapshots, fazer commit ou push. Ponha os pré-requisitos na imagem da sandbox ou prepare o host antes da revisão.
- Fique no que o shell aceita. O Bash 3.2 do macOS não tem `${value,,}` nem arrays associativos.
- Uma preocupação por script.
- Nada de sensor de árvore limpa. O contrato confere a árvore, e o Build a deixa suja entre os turnos de propósito.
- Nada de sensores para convenções de mensagem de commit em todo o histórico, nem para coisas que precisam de uma pessoa.

## O que pode dar errado

- `gate red after phase P2 (sensor 30-test, exit Some(1))`. Rode `bash .koi/sensors/30-test.sh` e corrija o que ele apontar.
- `gate review changed or missing`. Um script ou a barra mudou. Revise de novo no `yokai setup`.
- Um sensor passa no host e falha na sandbox. Falta uma ferramenta na imagem. Acrescente-a ao Dockerfile e refaça o build.
- Um sensor estoura o tempo. Aumente `sensor_timeout_secs` em `.koi/yokai.yml`, ou divida a verificação.
