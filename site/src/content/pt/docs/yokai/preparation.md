# Preparar um projeto

O yokai setup abre um assistente: escolha um agente e um modelo, confira o ambiente, revise os scripts de sensor e os tiers das fases e depois comece a execução ou salve e saia.

## Quando você precisa

O Yokai não executa uma fase enquanto uma pessoa não revisar o que ele vai fazer. Essa revisão acontece no setup. Você o abre uma vez por projeto e de novo quando as verificações, o ambiente ou a lista de fases mudam.

Três comandos abrem o mesmo assistente:

```bash
yokai setup         # sempre abre o assistente
yokai setup --once  # o mesmo, e Start run executa no máximo uma fase
yokai               # só abre se algo precisa de atenção; senão, executa
```

No cockpit, Setup (`p`) abre o assistente enquanto a execução está parada. Durante uma fase, ele espera a fase terminar.

O setup precisa de um terminal interativo no host e de um repositório Git. Em um repositório novo, ainda sem plano do Junji, ele pode salvar as escolhas de agente e modelo e depois mostra os comandos do Junji para rodar em seguida. Verificações, tiers das fases e execução esperam o plano existir.

## As etapas

O setup mostra só as etapas que o seu projeto precisa. Com um modelo só no host são três: Configuration, Checks, Review and start. Environment aparece quando você usa sandbox. Phases aparece quando os tiers usam modelos diferentes.

Uma linha do tempo vertical à esquerda mostra cada etapa e o estado dela. Clique em uma etapa, ou aperte o número dela, para voltar a ela. Olhar uma etapa não reinicia o trabalho dela. Nenhum turno de agente começa sem você pedir.

- Configuration. Primeiro escolha One model (um agente e um modelo para tudo) ou Use tiers (uma escolha por faixa: Low, Medium, High, Ultra). Depois escolha o agente (`a`), o modelo (`m`) e o ambiente (`e`). O menu de modelos é consultado ao vivo no agente por ACP, sem enviar prompt. Ele também oferece o padrão do agente, um ID personalizado e F5 para tentar de novo. Em Details e depois More settings ficam limites e candidatos de reserva.
- Environment (só com sandbox). O Yokai confere a sandbox. Se a sandbox precisa de uma imagem, ele propõe `.koi/Dockerfile.sandbox`. Approve and build salva o arquivo, faz o build da imagem e substitui a sandbox nomeada. Nada é construído sem essa aprovação.
- Checks. Os sensores existentes abrem para revisão. Se ainda não há nenhum, você escolhe. Continue without checks roda sem sensores: só o juiz revisa cada fase, nada roda os seus testes, e a escolha fica salva em `.koi/yokai.yml`. Propose with the agent pede uma proposta a partir da barra de verificação, do CI e dos scripts do pacote (um turno de agente, somente leitura); antes, você pode digitar instruções para ele, ou apertar Enter para pular. Ou escreva os scripts em `.koi/sensors` e escolha Reload. Selecione cada linha para ver o script, o comando que ele chama, o que cobre e do que precisa. Approve and test roda cópias temporárias no ambiente escolhido e só salva o gate inteiro se todas as verificações passarem. Request changes pede uma nova proposta.
- Phases (só com modelos diferentes por tier). Cada fase não concluída precisa de um tier e de um motivo. Use defaults preenche Medium onde falta tier, sem turno de agente. Propose with the agent pede um tier e um motivo por fase. Selecione uma linha para ler e edite em Details. Approve and continue salva nos cartões do quadro as escolhas novas ou editadas. Escolhas que você já aprovou não pedem nova aprovação.
- Review and start. As checagens de prontidão rodam. O resumo tem links de volta para cada etapa. A economia de tokens (Token savings) mostra aqui o estado atual: selecione para ligar ou desligar antes de começar (fica salvo em `.koi/yokai.yml`). Escolha Start run, Back ou Save and exit. Toda visita ao setup termina aqui, mesmo uma aberta pelo `yokai` sem argumentos.

## Navegação

As setas para cima e para baixo trocam de campo e de botão. As setas laterais mudam escolhas simples. Enter abre um seletor ou aperta um botão. Tab, o mouse e os atalhos de letra também funcionam. Escape fecha Details, sai de um editor de tier, cancela um trabalho em andamento ou sai de uma tela parada. Cancelar enquanto um agente escreve uma proposta primeiro pede que ele pare (`session/cancel`, até 11 segundos); aperte `c` de novo para parar na hora. Um erro de login ou uma recusa não é repetido: a mensagem diz o que corrigir.

Tarefas longas mostram uma Kitsune animada, o tempo decorrido e o que está rodando. `YOKAI_REDUCED_MOTION=1` deixa a Kitsune parada. A saída bruta fica em Details.

As etapas aprovadas continuam valendo se você sair. Rascunhos não aprovados pertencem só à visita atual.

## Preparar pelo chat

A skill auxiliar opcional `/yokai` faz as mesmas revisões pelo seu agente. O `koi setup` a instala, como em [Instalação](/docs/koi/install).

| No chat | O que você revisa |
| --- | --- |
| `/yokai sensors` | Os [scripts de sensor](/docs/yokai/sensors) |
| `/yokai assess` | O [tier de modelo e o motivo](/docs/architecture/models) de cada fase não concluída |
| `/yokai sandbox` | A [imagem e os pré-requisitos dela](/docs/yokai/sandbox) |

A skill e o assistente gravam os mesmos registros, então uma aprovação em um vale no outro. `yokai guidance sensors`, `assess` ou `sandbox` mostra as regras da skill no terminal.

A mesma skill tem uma operação fora da preparação: `/yokai turn` passa um prompt a outro agente. Não precisa de projeto preparado; veja [Passar uma tarefa a outro agente](/docs/yokai/turn).

## O que pode dar errado

- Uma verificação obrigatória não existe, por exemplo o projeto não tem comando de teste. O setup aponta a lacuna e não salva um gate completo. Acrescente a verificação real como um trabalho separado, muitas vezes uma fase de bootstrap rodada com `/junji next`, e volte.
- Uma verificação falha no teste de fumaça. Se o script está errado (erro de digitação, pasta errada, ferramenta faltando), corrija e teste de novo. Se o produto realmente falha, a verificação fica como está. Você pode registrar a revisão, mas a prontidão continua vermelha e nenhuma fase consegue terminar.
- O seletor de modelos está vazio. O agente não está logado. Faça login e aperte F5.
- Uma proposta falha. O Yokai tenta mais uma vez, somente leitura, e depois mostra o erro e o que fazer.
- Aprovar o setup não aprova fases com aprovação. Para isso, use `--allow-gated` ao iniciar.
