# begin

Comece um trabalho. O Junji cria .koi/run/, copia os templates e registra o que o repositório já tem, sem decidir nada.

## Quando usar

Rode `begin` primeiro, uma vez por trabalho, na raiz do repositório. É seguro rodar de novo: ele nunca sobrescreve um quadro ativo, um `METHOD.md` personalizado ou decisões que já estão no `CONTEXT.md`. Se o checkout já tem uma execução, leia o `nextAction` em `.koi/run/BOARD.json`.

## Como funciona

1. Cria `.koi/` e `.koi/run/` se não existirem. Não precisa de executável, configuração nem sensores.
2. Copia `METHOD.md`, `BOARD.json`, `NOTES.md` e `CONTEXT.md` dos templates da skill, byte a byte, e cria `phases/`. Um `BACKLOG.md` que já existe mantém a execução no formato antigo, em Markdown.
3. Examina o repositório e preenche no `CONTEXT.md` só o que consegue observar: o que é o projeto, termos de domínio candidatos (marcados como palpites), o mapa de arquivos, os comandos de build, teste e lint em `Toolchain`, onde ficam as especificações e as skills que o repositório pede aos agentes para seguir.
4. Para e informa `Next action: /junji plan`.

A barra de verificação, as decisões travadas e as diretrizes permanentes ficam vazias. Isso são decisões, e quem as toma é o `plan`.

## Exemplo

```text
/junji begin
```

Depois abra `.koi/run/CONTEXT.md`. Em um projeto Node, espere ver `Test: npm run test` em Toolchain. Se o seu `AGENTS.md` manda seguir uma skill de revisão, deve aparecer uma linha em Skills ligando essa skill a `judge`.

## O que pode dar errado

- O levantamento lista um comando que não funciona. O `begin` registra o que vê, não o que passa. O `plan` decide quais comandos entram na barra.
- Aparecem arquivos na raiz do repositório. Os caminhos são sempre `.koi/run/...`. Mova-os.
- Existem `BOARD.json` e `BACKLOG.md` ao mesmo tempo. O Junji aponta o conflito em vez de escolher. Mantenha um.

## Próximas cartas

- [![](/art/verbs/plan-card.webp) plan · Escrever o plano](/docs/junji/plan)
- [![](/art/verbs/research-card.webp) research · Conferir um fato](/docs/junji/research)
