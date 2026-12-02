# Arquivos do projeto

Se alguém passar uma tarefa pela metade para você, comece por `.koi/run/BOARD.json`. O quadro indica a fase em andamento. No arquivo da fase está o último resultado. Em `CONTEXT.md`, você encontra o comando para conferir por conta própria.

## Dentro da pasta

A pasta `run/` acompanha o trabalho atual. Um nível acima ficam os arquivos que o projeto pode reaproveitar em trabalhos futuros.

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
