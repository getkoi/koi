# Instalação e migração

Escolha a ferramenta que vai usar. Para trabalhar no chat, instale o Junji no seu agente. Para automatizar fases já preparadas, instale o Yokai.

## Preparar um projeto

No terminal, rode `npx skills add getkoi/junji`. Dentro do agente, use `/junji begin`. Instalações antigas podem mencionar `koi init` ou `koi setup`. Para preparar o contexto no chat, use `/junji begin`. Para configurar a execução pelo terminal, use `yokai setup`.

## Atualizar configurações existentes

No repositório que já usa o driver, consulte `yokai migrate --help`, revise as mudanças e use `yokai doctor` para conferir o resultado.

## Próximas cartas

- [![](/art/verbs/begin-card.webp) begin · Preparar o Junji](/docs/junji/begin)
- [![](/art/verbs/yokai-card.webp) Yokai · Configurar a execução](/docs/yokai)
