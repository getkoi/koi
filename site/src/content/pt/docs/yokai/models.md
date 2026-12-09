# Agentes e modelos

Com quais modelos começar, e exemplos de tiers para Claude Code, Codex, OpenCode e Cursor. Comece com um modelo só, e acrescente tiers quando uma fase mostrar que você precisa.

Comece com um modelo de código capaz. No `yokai setup`, escolha One model, escolha o seu agente e busque no menu de modelos dele. Rode uma fase delimitada antes de ajustar os tiers. [Tiers de modelo](/docs/architecture/models) explica como tiers, candidatos e papéis se encaixam, então esta página trata só de quais modelos pôr em cada um.

Estas sugestões foram conferidas em 28 de setembro de 2026. São pontos de partida práticos, e não um ranking de benchmark. Os IDs de modelo que o seu agente oferece por ACP dependem da sua conta, do provedor e do projeto, então o seletor do setup é a fonte do ID que o Yokai envia.

## Um modelo para cada tier

Um tier descreve a capacidade que uma fase pede. Os quatro tiers podem usar o mesmo modelo enquanto você aprende o fluxo.

| Tier | Tipo de trabalho | Modelos para testar |
| --- | --- | --- |
| Low | Edições mecânicas com critérios de aceite claros, como renomear um campo | Claude Haiku 4.5 ou GPT-6 Luna. Suba a fase de tier se o trabalho acabar pedindo design |
| Medium | Implementação delimitada com bons testes | Claude Sonnet 5.5 ou GPT-6 Sol, com o esforço padrão |
| High | Mudanças entre módulos, migrações, código desconhecido, invariantes sutis | Claude Opus 5.5 ou GPT-6 Astra. Revise com um tier mais forte quando os defeitos forem difíceis de detectar |
| Ultra | Diagnóstico difícil, ou trabalho muito acoplado em que mais uma tentativa falha custa caro | Claude Fable 5.1, quando o seu agente oferece, ou GPT-6 Astra com esforço maior. O Opus é uma boa escolha quando o Fable não está disponível |

O tier `ultra` do Yokai é uma faixa de candidatos. Ele não liga o modo Ultra de nome parecido de um agente.

## Claude Code

O Claude Code aceita os apelidos `haiku`, `sonnet` e `opus`. Eles seguem as versões que o seu provedor oferece e não fixam as versões citadas acima. Confira no setup se o seu adaptador oferece cada apelido, e use os IDs exatos dele quando forem diferentes.

```yaml
# .koi/yokai.yml: junte estas chaves às suas configurações
agent: claude
model: sonnet
tiers:
  low:
    - agent: claude
      model: haiku
  medium:
    - agent: claude
      model: sonnet
  high:
    - agent: claude
      model: opus
  ultra:
    - agent: claude
      model: opus
roles:
  judge:
    tier: high
```

O trabalho de rotina fica no Sonnet, as fases mecânicas usam o Haiku, e as fases mais difíceis e todas as revisões vão para o Opus. Se uma fase difícil mostrar que o Opus não basta, acrescente um candidato Fable a `ultra`, com o ID do seu seletor.

## Codex

O guia do Codex recomenda o Luna para tarefas focadas, o Sol para código do dia a dia e complexo, e o Astra para o trabalho mais difícil. Se o menu do seu Codex oferecer estes IDs:

```yaml
# .koi/yokai.yml
agent: codex
model: gpt-6-sol
tiers:
  low:
    - agent: codex
      model: gpt-6-luna
  medium:
    - agent: codex
      model: gpt-6-sol
  high:
    - agent: codex
      model: gpt-6-astra
  ultra:
    - agent: codex
      model: gpt-6-astra
roles:
  judge:
    tier: high
```

Deixe `effort` sem valor na primeira execução. Aumente em um candidato só depois de conferir as opções que o seu adaptador oferece. Mais esforço leva mais tempo e gasta mais tokens, e não muda o que a fase precisa passar.

## OpenCode e Cursor

O OpenCode usa IDs com o provedor na frente. Escolha um modelo no seletor do setup, ou rode `/models` dentro do OpenCode no mesmo projeto. Com uma conexão padrão da Anthropic que ofereça este ID, um setup de um modelo só pode usar:

```yaml
agent: opencode
model: anthropic/claude-sonnet-5-5
```

Para tiers, use a mesma estrutura acima com `agent: opencode` e os IDs completos do seu menu. Copie cada ID como ele aparece, porque os apelidos e as variantes de provedor mudam de projeto para projeto.

O Cursor CLI também entrega o menu de modelos por ACP, e os nomes exibidos podem ser diferentes dos IDs. O Composer 2.5 é uma opção econômica para implementação delimitada, e o Sonnet 5.5 e o Opus 5.5 servem como candidatos de medium e high quando a sua conta os oferece. Comece com o padrão configurado e depois escolha os IDs exatos no setup:

```yaml
agent: cursor
# Omita model para usar o padrão do agente.
```

Um modelo listado no site de um provedor pode não estar disponível no adaptador que você instalou. Um ID personalizado ainda precisa ser aceito pelo seletor de modelos ACP do agente.

## Gaste menos onde o trabalho permite

- Mantenha `medium` em um modelo geral confiável, e use `low` só para trabalho de fato mecânico.
- Suba uma fase difícil de tier em vez de pagar por muitos turnos de correção em um modelo fraco.
- Com orçamento menor, tire a configuração `roles.judge` para as revisões usarem o tier da fase. Mantenha o juiz ligado enquanto avalia um modelo.
- Reserve esforço maior para `high` e `ultra`. Um modo de serviço rápido pode custar mais, apesar do nome.

Para avaliar uma configuração, rode uma fase com um teto:

```bash
yokai --once --max-cost 5
```

Use `--max-tokens` quando o agente não informa custo. Depois leia a vista Sessions e o ledger para ver o uso real, as verificações que falharam e os turnos de correção.

## Reservas e modelo fixo

Cada tier pode listar candidatos de reserva em ordem de preferência, em Details e depois More settings. Todo candidato de reserva precisa dar conta do trabalho do tier. [Tiers de modelo](/docs/architecture/models#como-um-turno-escolhe-o-candidato) explica quando o Yokai passa para o candidato seguinte.

`--agent`, `--model` e `--effort` fixam um candidato para uma execução e pulam as listas de tier.

## O que pode dar errado

| O que você vê | O que fazer |
| --- | --- |
| O seletor não carrega os modelos | Faça login no agente, aperte F5 ou use o padrão do agente |
| Um ID personalizado é recusado | Copie o ID do seletor em vez de montá-lo a partir do site de um provedor |
| Uma fase gasta muitas iterações de correção em um tier baixo | Suba a fase de tier na etapa Phases. Não aumente o `max_iters` |
| O custo aparece como um traço | O agente não informa custo. Use `--max-tokens` como teto |

## Fontes

- [Visão geral dos modelos da Anthropic](https://platform.claude.com/docs/en/models/overview): nomes e posicionamento atuais dos modelos.
- [Configuração de modelos do Claude Code](https://code.claude.com/docs/en/model-config): apelidos, diferenças entre provedores e esforço.
- [Modelos do Codex](https://developers.openai.com/codex/models): modelos de código atuais e orientação sobre raciocínio.
- [Modelos do Cursor](https://cursor.com/docs/models): famílias disponíveis, Composer e modos de preço.
- [Modelos do OpenCode V2](https://opencode.ai/v2/docs/models): disponibilidade por projeto e referências de modelo.

Confira essas fontes de novo antes de mudar as recomendações, e rode uma fase representativa antes de adotar uma configuração nova no projeto inteiro.
