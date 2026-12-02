# Agentes e modelos

Com quais modelos começar e exemplos de mapeamento de tiers para Claude Code, Codex, OpenCode e Cursor. Comece com um modelo e acrescente tiers quando uma fase mostrar que você precisa deles.

Comece com um modelo de código capaz. Abra `yokai setup`, escolha One model, escolha o agente e busque no menu de modelos dele. Rode uma fase pequena antes de ajustar os tiers. [Tiers de modelo](/docs/architecture/models) explica como tiers, candidatos e papéis se encaixam.

Para a implementação do dia a dia, as nossas sugestões iniciais são Claude Sonnet 5.5 ou GPT-6 Sol. Para trabalho muito acoplado ou ambíguo, comece com Claude Opus 5.5 ou GPT-6 Astra. São pontos de partida práticos, não um ranking de benchmark.

Estas recomendações foram conferidas em 28 de setembro de 2026. Os nomes dos provedores abaixo vêm da documentação de modelos indicada nos links. A disponibilidade e os IDs exatos expostos por ACP dependem do agente, da conta, do provedor e do projeto. O seletor do setup é a fonte do ID que o Yokai vai enviar.

## O que cada tier quer dizer

Um tier descreve a capacidade de que uma fase precisa. Ele não é um preço, um modelo nem um nível de raciocínio fixo. Os quatro tiers podem usar o mesmo modelo enquanto você aprende o fluxo.

- Low: edições mecânicas com critérios de aceite claros, como renomear um campo ou atualizar uma documentação já estabelecida. Experimente Claude Haiku 4.5 ou GPT-6 Luna. Suba a fase de tier se o trabalho acabar pedindo design ou raciocínio amplo.
- Medium: implementação delimitada e com bons testes, como adicionar, concluir e filtrar no Daylist. Comece com Claude Sonnet 5.5 ou GPT-6 Sol no esforço padrão.
- High: mudanças entre módulos, migrações, código desconhecido ou invariantes sutis. Comece com Claude Opus 5.5 ou GPT-6 Astra. Use um tier de revisão mais forte quando os defeitos forem difíceis de detectar.
- Ultra: diagnóstico fora do comum ou trabalho muito acoplado, em que mais uma tentativa fracassada sairia cara. Experimente Claude Fable 5.1 quando o seu agente oferecer, ou GPT-6 Astra com um esforço de raciocínio maior. O Opus continua uma boa escolha quando o Fable não está disponível.

O tier `ultra` do Yokai é uma faixa de candidatos. Ele não liga o modo Ultra de nome parecido de nenhum agente.

## Uma configuração equilibrada para Claude

O Claude Code aceita os apelidos `haiku`, `sonnet` e `opus`. Eles seguem as versões disponíveis no seu provedor e não fixam as versões citadas acima. Confira no setup se o seu adaptador ACP oferece cada apelido. Use os IDs exatos anunciados quando forem diferentes.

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

Assim o trabalho de rotina fica no Sonnet, as fases mecânicas usam o Haiku e as fases mais difíceis e as revisões vão para o Opus. Quando uma fase difícil mostrar que o Opus não basta, considere um candidato Fable para `ultra`, com o ID que aparece no seu seletor.

## Uma configuração equilibrada para Codex

O guia atual do Codex recomenda Luna para tarefas focadas, Sol para código do dia a dia e complexo, e Astra para o trabalho mais difícil. Se o menu ACP do Codex oferece esses IDs:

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

Deixe o esforço sem definir na primeira execução. Aumente-o para um candidato específico só depois de conferir as opções que o seu adaptador oferece. Mais esforço em geral leva mais tempo e usa mais tokens. Ele não muda os critérios de aceite da fase.

## OpenCode e Cursor

O OpenCode usa IDs com o nome do provedor. Escolha um modelo no seletor do setup, ou consulte `/models` dentro do OpenCode no mesmo projeto. Em uma conexão Anthropic padrão que ofereça este ID, o setup de um modelo pode usar:

```yaml
agent: opencode
model: anthropic/claude-sonnet-5-5
```

Para tiers, use a mesma estrutura de lista de candidatos acima, com `agent: opencode` e os IDs completos do seu menu. Por exemplo, use as entradas Haiku, Sonnet, Opus e Fable disponíveis para as quatro faixas. Uma conexão OpenAI pode usar as entradas Luna, Sol e Astra disponíveis. Apelidos de provedor e variantes de modelo dependem do projeto. Copie a referência anunciada em vez de montar uma.

O Cursor CLI também entrega o menu de modelos por ACP. O Composer 2.5 é uma opção econômica para avaliar em implementação delimitada. Claude Sonnet 5.5 e Claude Opus 5.5 são bons candidatos medium e high quando a sua conta os oferece. Os nomes de exibição e os IDs de modelo do Cursor podem ser diferentes. Comece com o padrão configurado e depois escolha IDs exatos pelo setup:

```yaml
agent: cursor
# Omita model para usar o padrão do agente.
```

Um modelo aparecer no site do provedor não garante que o adaptador da CLI instalada o ofereça. Se o seletor não carregar, confira o login do agente, aperte F5 para tentar de novo ou use o padrão. Um ID de modelo personalizado ainda precisa ser aceito pelo seletor de modelos ACP do agente.

## Gaste menos onde o trabalho permite

Mantenha o medium em um modelo de código geral e confiável. Use o low só para fases realmente mecânicas. Suba de tier o trabalho difícil em vez de gastar muitos turnos de correção com um modelo fraco demais.

Para um orçamento menor, omita o ajuste `roles.judge`, para que as revisões herdem o tier da fase. Mantenha o juiz ligado enquanto avalia um modelo. Reserve candidatos com mais esforço para trabalho high e ultra. Modos de serviço rápidos podem custar mais. O nome não indica um modelo mais barato.

Rode uma fase com um orçamento por execução enquanto avalia um mapeamento:

```bash
yokai --once --max-cost 5
```

O relato de custo depende do agente. Use `--max-tokens` quando o custo não estiver disponível. Os limites são conferidos antes de mais trabalho, e um turno em andamento pode passar do orçamento restante. Veja Sessions e o ledger da execução para conferir o uso real, as falhas de verificação e os turnos de correção.

## Escolhas por fase e por papel

Candidatos de modelo reutilizáveis ficam em `.koi/yokai.yml`. Cada cartão revisado em `BOARD.json` carrega o próprio objeto `yokai`. Por exemplo:

```json
{"model-tier": "high", "reason": "A recuperação do armazenamento mexe em estado compartilhado e no comportamento ao recarregar."}
```

Execuções antigas em Markdown guardam as avaliações de fase no YAML do trabalho.

Use a etapa Phases da linha do tempo para ver essas escolhas. Plan, coder, judge e seal normalmente herdam o tier da fase. Repair, fix e triage usam ultra por padrão. `roles.<role>.tier` muda essa escolha. A [economia de tokens](/docs/yokai/run#sessões-e-economia-de-tokens) usa os perfis do coder e do juiz e ignora os perfis separados de plan, seal e recuperação.

Cada tier pode listar vários candidatos em ordem de preferência. O Yokai tenta o próximo candidato quando um turno não consegue abrir porque o preferido está inacessível, limitado ou instável. Um teste que falha é feedback sobre o produto, não motivo para passar a outro candidato. Toda reserva ainda precisa dar conta do trabalho do tier.

Escolha Use tiers na primeira pergunta do setup, ou abra Tiers, para editar cada faixa. Em Details e depois More settings também ficam as listas ordenadas de reserva. Salvar One model aplica aquele par de agente e modelo às quatro faixas. As flags `--agent`, `--model` e `--effort` fixam a execução e pulam a busca entre candidatos.

## O que pode dar errado

- O seletor não carrega os modelos. Faça login no agente, aperte F5 ou use o padrão do agente.
- Um ID de modelo personalizado é recusado. O seletor ACP do agente precisa aceitar o ID. Copie do seletor em vez de montar a partir do site do provedor.
- Uma fase gasta muitas iterações de correção em um tier baixo. Suba-a de tier na etapa Phases em vez de aumentar `max_iters`.
- O custo aparece como um traço. O agente não informa custo. Use `--max-tokens` como teto.

## Fontes e atualizações

- [Visão geral dos modelos da Anthropic](https://platform.claude.com/docs/en/models/overview): nomes e posicionamento atuais dos modelos.
- [Configuração de modelos do Claude Code](https://code.claude.com/docs/en/model-config): apelidos, diferenças entre provedores e esforço.
- [Modelos do Codex](https://developers.openai.com/codex/models): modelos de código atuais e orientação de raciocínio.
- [Modelos do Cursor](https://cursor.com/docs/models): famílias disponíveis, Composer e modos de preço.
- [Modelos do OpenCode V2](https://opencode.ai/v2/docs/models): disponibilidade por projeto e referências de modelo.

Confira essas fontes de novo ao mudar as recomendações. Valide os IDs escolhidos pelo agente instalado e rode uma fase representativa antes de adotar um mapeamento novo no projeto inteiro.
