# design

Combine o que a pessoa vai ver e o que acontece quando ela age, antes de escrever qualquer código de interface. O Junji salva isso como um contrato obrigatório em .koi/run/DESIGN.md.

## Quando usar

Use quando a mudança tem uma superfície para pessoas: uma página web, uma tela de celular, uma interface de terminal, uma página de documentação. Rode depois do `begin`, antes da fase que constrói a interface. O `plan` e o `iterate` o iniciam sozinhos quando o trabalho é voltado a pessoas e não existe `DESIGN.md`. Ele nunca muda o `nextAction`.

## Como funciona

1. O Junji procura o documento de design do próprio projeto (muitas vezes um `DESIGN.md` na raiz) e o trata como documento pai. Ele nunca sobrescreve esse arquivo.
2. Segue qualquer skill de design listada para `design` em `CONTEXT.md › Skills`.
3. Estuda as referências que você der: URLs, capturas de tela, código de interface existente. Sem nenhuma, pede uma ou confirma uma direção nova.
4. Resolve as escolhas em aberto com você e grava `.koi/run/DESIGN.md`.

A partir daí, toda fase que entrega algo voltado a pessoas precisa obedecer ao `DESIGN.md` com o mesmo peso de uma decisão travada.

## Exemplo

```text
/junji design A lista de tarefas no celular e no desktop. Siga o nosso DESIGN.md. O que uma lista vazia mostra, e para onde vai o foco depois de adicionar uma tarefa?
```

## O que pode dar errado

- Não há referências nem documento de design do projeto. O Junji pergunta antes de começar. Dê a ele algo em que se apoiar.
- O design muda no meio do trabalho. Rode `design` ou `grill` de novo para atualizar o `DESIGN.md`. Uma regra que só existe no chat não chega às fases que rodam sozinhas.

## Próximas cartas

- [![](/art/verbs/plan-card.webp) plan · Escrever o plano](/docs/junji/plan)
- [![](/art/verbs/grill-card.webp) grill · Esclarecer um requisito](/docs/junji/grill)
