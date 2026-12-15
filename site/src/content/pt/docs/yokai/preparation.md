# Preparar um projeto

O yokai setup abre um único assistente: escolha um agente e um modelo, confira o ambiente, revise os scripts de sensor e os tiers das fases, e depois inicie a execução ou salve e saia.

O Yokai não roda uma fase antes de uma pessoa revisar o que ele vai fazer. Essa revisão acontece no `yokai setup`. Você abre o setup uma vez por projeto, e de novo quando as verificações, o ambiente ou a lista de fases mudam.

## Abra o setup

```bash
yokai setup         # sempre abre o assistente
yokai setup --once  # igual, e Start run roda no máximo uma fase
yokai               # abre só se algo pedir atenção; senão executa
```

No cockpit, o `p` abre o setup enquanto a execução está parada. Durante uma fase, ele espera a fase terminar.

O setup precisa de um terminal interativo no host e de um repositório Git. Em um repositório ainda sem plano do Junji, ele salva o agente e o modelo escolhidos e mostra os comandos do Junji a rodar em seguida. As verificações, os tiers das fases e a execução esperam o plano existir.

## As etapas

O setup mostra só as etapas que o seu projeto precisa. Com um modelo só no host, são três.

<figure class="diagram" aria-labelledby="dg-setup-caption">
<figcaption id="dg-setup-caption">As etapas do setup</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-setup-caption">
<svg viewBox="0 0 560 200" width="560" height="200" role="img" aria-labelledby="dg-setup-title dg-setup-desc">
<title id="dg-setup-title">As etapas do yokai setup</title>
<desc id="dg-setup-desc">O setup passa por Configuration, Environment, Checks, Phases e Review and start. Environment só aparece com sandbox. Phases só aparece quando os tiers usam modelos diferentes.</desc>
<defs><marker id="dg-setup-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="48">Configuration</text>
<path class="dg-line" d="M164 48H196" marker-end="url(#dg-setup-head)"/>
<rect class="dg-box" x="200" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="48">Environment</text>
<text class="dg-note" x="280" y="88">só com sandbox</text>
<path class="dg-line" d="M364 48H396" marker-end="url(#dg-setup-head)"/>
<rect class="dg-box" x="400" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="48">Checks</text>
<path class="dg-line" d="M480 76V116" marker-end="url(#dg-setup-head)"/>
<rect class="dg-box" x="400" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="144">Phases</text>
<text class="dg-note is-end" x="552" y="184">só com modelos diferentes por tier</text>
<path class="dg-line" d="M396 144H364" marker-end="url(#dg-setup-head)"/>
<rect class="dg-box is-solid" x="200" y="120" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="144">Review and start</text>
</svg>
</div>
</figure>

| Etapa | Aparece | O que você faz |
| --- | --- | --- |
| Configuration | Sempre | Escolha One model (um agente e um modelo para tudo) ou Use tiers (uma escolha por faixa). Depois escolha o agente (`a`), o modelo (`m`) e o ambiente (`e`). Em Details e depois More settings ficam os limites e os candidatos de reserva |
| Environment | Com sandbox | O Yokai confere a sandbox e propõe `.koi/Dockerfile.sandbox` se ela precisa de uma imagem. Approve and build salva o arquivo, monta a imagem e substitui a sandbox nomeada. Nada é montado sem essa aprovação |
| Checks | Sempre | Revise os scripts de sensor. Veja [A etapa Checks](#a-etapa-checks) |
| Phases | Quando os tiers usam modelos diferentes | Dê um tier e um motivo a cada fase não concluída. Use defaults preenche Medium sem turno de agente, e Propose with the agent pede os dois. Approve and continue salva nos cartões do quadro |
| Review and start | Sempre | As checagens de prontidão rodam, e o resumo tem links de volta para cada etapa. Ligue ou desligue a economia de tokens (Token savings) aqui. Depois escolha Start run, Back ou Save and exit |

O menu de modelos vem ao vivo do agente por ACP, sem enviar prompt. Ele também oferece o padrão do agente, um ID personalizado e F5 para tentar de novo.

Uma linha do tempo à esquerda mostra cada etapa e o estado dela. Clique em uma etapa, ou aperte o número dela, para voltar a ela. Olhar uma etapa não reinicia o trabalho dela, e nenhum turno de agente começa sem você pedir. As etapas aprovadas continuam valendo se você sair, e os rascunhos não aprovados pertencem só à visita atual.

### A etapa Checks

Os sensores existentes abrem para revisão. Se ainda não há nenhum, você escolhe como obtê-los:

| Escolha | O que acontece |
| --- | --- |
| Propose with the agent | Um turno de agente, somente leitura, escreve os scripts a partir da barra de verificação, do CI e dos scripts do pacote. Antes, você pode digitar instruções, ou apertar Enter para pular |
| Escrever você mesmo | Ponha os scripts em `.koi/sensors/` e escolha Reload |
| Continue without checks | A execução fica sem sensores: só o juiz revisa cada fase, e nada roda os seus testes. A escolha fica salva em `.koi/yokai.yml` |

Selecione uma linha para ver o script, o comando que ele chama, o que cobre e do que precisa. Approve and test roda cópias temporárias no ambiente escolhido e só salva o gate se todas as verificações passarem. Request changes pede uma proposta nova. [Sensores](/docs/yokai/sensors) traz as regras que um script precisa seguir.

## Teclas

| Tecla | Ação |
| --- | --- |
| Setas para cima e para baixo | Trocam de campo e de botão |
| Setas laterais | Mudam uma escolha simples |
| Enter | Abre um seletor ou aperta um botão |
| Escape | Fecha Details, sai de um editor de tier, cancela um trabalho em andamento ou sai de uma tela parada |
| `c`, durante uma proposta | Pede que o agente pare, por até 11 segundos. Aperte `c` de novo para parar na hora |

Tab, o mouse e os atalhos de letra também funcionam. Um erro de login ou uma recusa não é repetido: a mensagem diz o que corrigir.

Tarefas longas mostram uma Kitsune animada, o tempo decorrido e o que está rodando, com a saída bruta em Details. `YOKAI_REDUCED_MOTION=1` deixa a Kitsune parada.

## Preparar pelo chat

A skill auxiliar opcional `/yokai` faz as mesmas revisões pelo seu agente. O `koi setup` a instala, como em [Instalar](/docs/koi/install).

| No chat | O que você revisa |
| --- | --- |
| `/yokai setup` | Tudo, em ordem: o agente que o Yokai dirige (encontrado na sua máquina ou instalado do registro), o modelo ou os tiers, o ambiente e depois as três revisões abaixo. No fim, oferece iniciar a execução |
| `/yokai sensors` | Os [scripts de sensor](/docs/yokai/sensors) |
| `/yokai assess` | O [tier de modelo e o motivo](/docs/architecture/models) de cada fase não concluída |
| `/yokai sandbox` | A [imagem e os pré-requisitos dela](/docs/yokai/sandbox) |

A skill e o assistente gravam os mesmos registros, então uma aprovação em um vale no outro. `yokai guidance sensors`, `assess` ou `sandbox` mostra as regras da skill no terminal.

## O que pode dar errado

| O que você vê | O que fazer |
| --- | --- |
| Uma verificação exigida não existe, por exemplo o projeto não tem comando de teste | O setup aponta a lacuna e não salva um gate completo. Crie a verificação real como um trabalho à parte, muitas vezes uma fase de bootstrap rodada com `/junji next`, e volte |
| Uma verificação falha no teste | Se o script está errado (um erro de digitação, a pasta errada, uma ferramenta que falta), corrija e teste de novo. Se o produto falha de verdade, a verificação fica como está: você pode registrar a revisão, mas nenhuma fase termina até ela passar |
| O seletor de modelos está vazio | O agente está sem login. Faça login e aperte F5 |
| Uma proposta falha | O Yokai tenta mais uma vez, somente leitura, e depois mostra o erro e o que fazer |
| Uma fase com aprovação ainda para depois do setup | Aprovar o setup não aprova fases com aprovação. Use `--allow-gated` ao rodar |
