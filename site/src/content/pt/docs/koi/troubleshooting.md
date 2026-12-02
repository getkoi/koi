# Problemas de instalação

Primeiro identifique se o problema está na skill, no plano ou no ambiente em que os testes rodam.

1. Se o agente não conhece `/junji`, confira a instalação da skill no agente selecionado.
2. Se falta o quadro, confira o diretório atual e procure `.koi/run/`. Comece com `/junji begin` somente se for um trabalho novo. Execuções antigas podem usar `BACKLOG.md`.
3. Se um teste falha, rode o comando de `CONTEXT.md` no mesmo ambiente. Registre a saída e corrija a causa.
4. Se o Yokai para antes da fase, rode `yokai doctor --probe` e consulte o [diagnóstico do driver](/docs/yokai/troubleshooting).

## Próximas cartas

- [![](/art/verbs/begin-card.webp) begin · Localizar o contexto](/docs/junji/begin)
- [![](/art/verbs/next-card.webp) next · Conferir uma fase](/docs/junji/next)
