# consolidate

Encerre a execução. O Junji transforma os registros das fases em um único documento na pasta de especificações do repositório e remove .koi/run/ no mesmo commit.

## Quando usar

Use quando todas as fases estiverem concluídas e você aceitar o resultado. Se uma revisão pediu correções, faça-as primeiro. Se ainda quer mudanças, use o `iterate` enquanto a execução está aberta. A consolidação apaga a pasta de trabalho, por isso o Junji pede a sua confirmação.

## Como funciona

1. Recusa se algum cartão não estiver `done`.
2. Lê cada arquivo de fase (principalmente os Outcomes), o `NOTES.md`, o plano e o `CONTEXT.md`, inclusive o formato da entrega.
3. Escreve um documento com a estrutura registrada em `CONTEXT.md › Deliverable spec model`: o que o sistema é, as decisões, uma história curta das fases e as armadilhas. É documentação, não changelog.
4. Salva onde o modelo de especificação manda (seu `docs/adr/`, `rfcs/` ou `specs/`), com um nome tirado do que foi entregue.
5. Em um único commit, acrescenta o documento e roda `git rm -r .koi/run/`.

Todo o resto em `.koi/` continua: configurações do Yokai, sensores, a receita da sandbox. O histórico do Git guarda os registros das fases.

## Exemplo

```text
/junji consolidate
```

O Junji mostra o documento proposto. Leia, confirme e confira o commit: um arquivo novo, e `.koi/run/` removida.

## O que pode dar errado

- Um cartão não está concluído. O Junji recusa e diz qual é.
- Uma execução sem supervisão nunca deve consolidar. O `METHOD.md` proíbe isso. Se acontecer, restaure `.koi/run/` pelo Git.
- Você quer o registro de custos. Copie `.koi/run/ledger.jsonl` antes de confirmar.

## Próximas cartas

- [![](/art/verbs/iterate-card.webp) iterate · Estender uma execução aberta](/docs/junji/iterate)
- [![](/art/verbs/begin-card.webp) begin · Examinar um repositório](/docs/junji/begin)
