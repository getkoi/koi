# Sensores

Um sensor é um script de shell que roda uma verificação do projeto. O Yokai roda os sensores depois de cada turno do coder e depois do Seal, para na primeira falha e aponta o script que falhou.

Um sensor é um script em `.koi/sensors/` que chama uma verificação que o projeto já tem, como `npm run test` ou `cargo clippy`. Sair com 0 significa que passou. Juntos, os sensores formam o gate, que só fica verde quando todos passam.

<figure class="diagram" aria-labelledby="dg-gate-caption">
<figcaption id="dg-gate-caption">O gate roda os sensores em ordem</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-gate-caption">
<svg viewBox="0 0 560 144" width="560" height="144" role="img" aria-labelledby="dg-gate-title dg-gate-desc">
<title id="dg-gate-title">Como o gate roda os sensores</title>
<desc id="dg-gate-desc">O Yokai roda os scripts de sensor na ordem dos nomes. Quando todos saem com 0, o gate fica verde. O primeiro script que falha interrompe o gate, que fica vermelho.</desc>
<defs><marker id="dg-gate-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="120" height="48" rx="4"/>
<text class="dg-label" x="60" y="48">10-lint</text>
<path class="dg-line" d="M124 48H140" marker-end="url(#dg-gate-head)"/>
<rect class="dg-box" x="144" y="24" width="120" height="48" rx="4"/>
<text class="dg-label" x="204" y="48">20-typecheck</text>
<path class="dg-line" d="M268 48H284" marker-end="url(#dg-gate-head)"/>
<rect class="dg-box" x="288" y="24" width="120" height="48" rx="4"/>
<text class="dg-label" x="348" y="48">30-test</text>
<path class="dg-line" d="M412 48H428" marker-end="url(#dg-gate-head)"/>
<rect class="dg-box is-solid" x="432" y="24" width="128" height="48" rx="4"/>
<text class="dg-label is-reverse" x="496" y="48">Gate verde</text>
<text class="dg-note" x="350" y="8">todos saem com 0</text>
<path class="dg-line is-dashed" d="M204 76V112H428" marker-end="url(#dg-gate-head)"/>
<text class="dg-note is-start" x="212" y="98">primeira falha</text>
<rect class="dg-box" x="432" y="88" width="128" height="48" rx="4"/>
<text class="dg-label" x="496" y="112">Gate vermelho</text>
</svg>
</div>
</figure>

O Yokai precisa de sensores revisados antes de rodar qualquer fase. Só com o Junji eles são opcionais, porque o Junji roda direto os comandos da barra de verificação. [Verificação no disco](/docs/architecture/verification) explica a diferença.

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

Rode um deles na raiz do repositório, como o Yokai faz:

```bash
bash .koi/sensors/30-test.sh
```

## Receitas prontas

As [receitas de sensores](/receitas) são 30 scripts prontos para copiar, para Rust, Node, Python, Go e docs. Esta é a de testes com Vitest, que escolhe o gerenciador de pacotes pelo lockfile e usa `vitest run` para o modo watch não travar a execução:

```bash
#!/usr/bin/env bash
# .koi/sensors/40-vitest.sh
set -euo pipefail

if command -v pnpm >/dev/null 2>&1 && [[ -f pnpm-lock.yaml ]]; then
  pnpm exec vitest run
elif command -v bun >/dev/null 2>&1 && [[ -f bun.lockb || -f bun.lock ]]; then
  bunx vitest run
else
  npx vitest run
fi
```

| Você quer conferir | Receita |
| --- | --- |
| Testes em um projeto Node | [Testes com Vitest](/receitas#node-vitest) |
| Avisos do compilador em Rust | [Avisos do Clippy](/receitas#rust-cargo-clippy) |
| Cobertura mínima em Python | [Cobertura mínima com pytest](/receitas#python-pytest-cov) |

## Como o Yokai os roda

| Regra | Detalhe |
| --- | --- |
| Onde | Na raiz do repositório |
| Ordem | A ordem dos nomes de arquivo, então os prefixos numéricos a definem |
| Em uma falha | A primeira saída diferente de zero para o gate. O Yokai a registra como `failed_sensor`, o nome do arquivo sem `.sh` |
| Limite de tempo | `sensor_timeout_secs` por script, 900 segundos por padrão |
| Sem scripts | A execução para antes do primeiro turno de agente |
| No setup | O teste roda todos os scripts mesmo depois de uma falha, para você ver todos os resultados de uma vez |

## Revisão

Você revisa os sensores na [etapa Checks](/docs/yokai/preparation#a-etapa-checks) do `yokai setup`.

- **Uma proposta mostra de onde veio.** Cada sensor proposto traz o comando de origem, o que cobre, a pasta de trabalho e os pré-requisitos. As propostas saem da barra de verificação, das instruções do repositório, dos arquivos de CI e dos scripts do pacote.
- **O gate é salvo inteiro.** Approve and test roda cópias temporárias no ambiente escolhido. Só quando todas as verificações passam o Yokai salva o gate e grava as impressões digitais em `gate_review`, no `.koi/yokai.yml`.
- **Um script quebrado não é um produto que falha.** Um defeito do script, como sintaxe errada ou uma ferramenta que falta, volta para uma proposta nova. Uma falha real do produto fica como está.
- **Remover um sensor pede um motivo declarado.** Falhar não é motivo. Os scripts trocados ou removidos ficam na pasta como cópias ocultas `.before-review-*`, que o Yokai não roda.

Editar a barra de verificação ou qualquer sensor invalida a revisão. [Verificação no disco](/docs/architecture/verification#revisão-do-gate) lista todos os casos.

## Regras para escrever um sensor

| Regra | Motivo |
| --- | --- |
| Chame um comando que existe | Não invente verificações com `grep` ou programas de teste embutidos, e nunca escreva um script que sempre passa. Uma verificação que falta é uma lacuna a corrigir no projeto |
| Confie na pasta de trabalho que o Yokai define | Não calcule a raiz a partir de `$0` ou `BASH_SOURCE`, porque as cópias temporárias ficam em outro caminho. Use `cd subprojeto` só quando o comando precisa |
| Observe, não mude | Nada de instalar dependências, baixar bancos de dados, corrigir automaticamente, regravar snapshots, fazer commit ou push. Ponha os pré-requisitos na imagem da sandbox, ou prepare o host antes da revisão |
| Fique no que os shells antigos aceitam | O macOS vem com o Bash 3.2, que não tem `${value,,}` nem arrays associativos |
| Um assunto por script | Assim o nome do sensor que falhou diz o que quebrou |
| Nenhum sensor de árvore limpa | O contrato confere a árvore, e o Build a deixa suja entre os turnos de propósito |
| Nada que um script não consiga julgar | Nenhuma regra de mensagem de commit sobre todo o histórico, e nada que precise de uma pessoa |

## O que pode dar errado

| O que você vê | O que fazer |
| --- | --- |
| `gate red after phase P2 (sensor 30-test, exit Some(1))` | Rode `bash .koi/sensors/30-test.sh` e corrija o que ele apontar |
| `gate review changed or missing` | Um script ou a barra mudou. Revise de novo no `yokai setup` |
| Um sensor passa no host e falha na sandbox | Falta uma ferramenta na imagem. Acrescente no Dockerfile e monte a imagem de novo |
| Um sensor estoura o tempo | Aumente o `sensor_timeout_secs` no `.koi/yokai.yml`, ou divida a verificação |
