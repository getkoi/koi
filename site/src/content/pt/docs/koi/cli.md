# Migrar da CLI do Koi

O antigo comando koi de preparação de projeto não existe mais; o koi de hoje instala e confere as ferramentas. Use o Junji para o trabalho do método e o yokai para preparar o projeto. Rode yokai migrate uma vez para levar as configurações antigas.

Versões anteriores traziam um executável `koi` que preparava projetos. Esse comando foi removido, sem camada de compatibilidade. Desde o 1.0 alpha existe um novo executável `koi`, com outra função: ele instala a skill Junji e o Yokai (`koi setup`), atualiza os dois (`koi update`), confere a instalação (`koi doctor`) e move os cartões do quadro (`koi board`). Ele nunca prepara um projeto nem grava configurações do Yokai. Veja [Instalação](/docs/koi/install).

## O que mudou nos comandos

| Antes | Agora |
| --- | --- |
| `koi setup`, `koi init` (preparação do projeto) | `yokai setup` (ou só `yokai`, que prepara o que falta). O `koi setup` de hoje instala as skills e o Yokai |
| `koi doctor` (checagens do projeto) | `yokai doctor`, com `--probe` opcional. O `koi doctor` de hoje confere a instalação e roda o `yokai doctor` dentro de um projeto |
| Criar a pasta de trabalho | `/junji begin`, sem executável |

## Leve as configurações antigas

Na raiz do repositório:

```bash
yokai migrate
```

A migração lê `.koi/run/config.yml` e `.koi/sandbox.yml`. Valores reutilizáveis vão para `.koi/yokai.yml`, com as configurações de sandbox na chave `sandbox:`. Valores só deste trabalho vão para `.koi/run/yokai.yml`. Os originais ficam intactos, byte a byte, como `config.yml.legacy` e `sandbox.yml.legacy`.

Todo campo aceito é preservado: timeouts, guias, cooldowns de tier, campos de sandbox personalizados. Arquivos ilegíveis, YAML malformado e configurações desconhecidas geram erro. Eles nunca são trocados em silêncio por valores padrão.

Se um valor antigo conflita com um valor que já está nos arquivos novos, a migração lista os caminhos dos campos e não muda nada. Edite os arquivos para resolver, ou escolha um lado:

```bash
yokai migrate --prefer legacy
yokai migrate --prefer new
```

A escolha só decide os campos em conflito. Você pode rodar a migração de novo sem risco. Ela aceita um backup idêntico deixado por uma execução interrompida, mas nunca sobrescreve um diferente.

Um recibo antigo `.koi/gate-review.yml` vira impressões digitais compactas em `.koi/yokai.yml` só se bater exatamente com a barra de verificação e os sensores atuais. Um recibo desatualizado fica onde está e é apontado. Mesmo um recibo que bate não prova em qual ambiente foi testado. Por isso, abra `yokai setup` depois e rode a revisão de fumaça uma vez.

## O que a migração não toca

O plano, `METHOD.md` e `CONTEXT.md` personalizados, o progresso e os sensores ficam como estão. A migração não inventa avaliações de fase. Aprove-as na etapa Phases do `yokai setup`. O modo headless nunca migra.

Para adotar templates mais novos do Junji em um trabalho em andamento, junte as mudanças às suas cópias manualmente e mantenha as seções personalizadas. Um trabalho novo recebe os templates atuais com `/junji begin`.

## Próximas cartas

- [![](/art/verbs/begin-card.webp) begin · Preparar o Junji](/docs/junji/begin)
- [![](/art/verbs/yokai-card.webp) Yokai · Configurar a execução](/docs/yokai)
