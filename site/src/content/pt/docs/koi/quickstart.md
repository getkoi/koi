# Primeira execução

Planeje uma mudança em um repositório existente com o Junji, execute a primeira fase e, se quiser, passe o resto para o Yokai.

Esta página parte do princípio de que você já [instalou](/docs/koi/install) a skill Junji. Vai começar de um repositório vazio? Siga o [passo a passo](/docs/koi/greenfield).

## Planeje e execute com o Junji

Abra o agente de código na raiz do repositório e rode estes verbos, nesta ordem. São mensagens para o agente, não comandos de shell.

```text
/junji begin
/junji plan Adicionar exportação CSV à página de pedidos. Pronto quando o usuário consegue baixar todos os pedidos, inclusive das páginas seguintes, e o arquivo abre em uma planilha.
/junji refine
/junji next
```

1. `begin` cria `.koi/run/` e registra o que encontra: linguagens, comandos de build e de teste, skills. Ele não decide nada.
2. `plan` faz perguntas até a mudança ficar bem definida. Depois escreve `PLAN.md` e a barra de verificação em `CONTEXT.md`: os comandos que toda fase precisa passar.
3. `refine` divide o plano em fases, salvas como cartões em `.koi/run/BOARD.json`, e marca com aprovação as irreversíveis.
4. `next` executa a primeira fase: escreve o plano da fase, implementa, roda todos os comandos da barra e faz o commit.

Confira o resultado antes de continuar:

```bash
git log -1 --stat
cat .koi/run/BOARD.json
```

O primeiro cartão deve mostrar `"status": "done"` com um resultado curto, e `nextAction` deve ser `/junji next`. Se a primeira fase ficou certa, deixe o resto rodar sozinho com `/junji goal`. Ele executa cada fase restante em um subagente novo e para numa verificação vermelha, numa fase com aprovação ou no fim do quadro. Você também pode seguir com `/junji next`, uma fase por vez. Veja [Rodar sozinho](/docs/koi/autonomous).

Quando todas as fases terminarem, teste a mudança você mesmo. Para acrescentar trabalho, use `/junji iterate <pedido>`. Quando aceitar o resultado, `/junji consolidate` grava o documento final no repositório e remove `.koi/run/`.

## Passe as fases restantes para o Yokai

Com o [Yokai instalado](/docs/koi/install#3-instale-o-yokai-opcional) e o agente logado, rode no mesmo repositório:

```bash
yokai setup --once
```

O setup abre um assistente com cinco etapas:

1. Configuration. Escolha One model ou Use tiers e, em seguida, o agente, o modelo e o ambiente (host ou sandbox).
2. Environment. O Yokai confere o host ou a sandbox. Uma sandbox que precisa de imagem nova espera você aprovar o build.
3. Checks. O Yokai propõe scripts de sensor a partir da sua barra de verificação, ou abre os que já existem. Leia e escolha Approve and test. Ele só salva as verificações se todas passarem.
4. Phases. O Yokai propõe um tier de modelo e um motivo para cada fase não concluída. Escolha Approve and continue.
5. Review and start. Escolha Start run. Save and exit guarda as configurações sem iniciar nenhuma fase.

`--once` executa uma única fase e para, para você conferir o primeiro commit. Quando confiar no resultado, um `yokai` sem argumentos reaproveita as configurações salvas e executa as fases restantes sozinho, até uma fase com aprovação, uma parada ou o fim do quadro. O `yokai --headless` faz o mesmo sem o cockpit.

```bash
yokai                   # executa as fases restantes com as configurações salvas
yokai setup             # reabre o assistente
yokai doctor --probe    # confere as ferramentas e o login do agente
```

A máquina que roda o Yokai não precisa da skill Junji. O Yokai lê os arquivos que o Junji escreveu.

## O que pode dar errado

- `plan` não para de perguntar. É de propósito: ele para quando nenhuma pergunta aberta pode mudar a implementação. Responda, ou diga quais quer adiar.
- Um comando da barra falha durante o `next`. A fase fica em `building` e nada entra em commit. Corrija a causa no mesmo chat, ou rode `next` de novo. O Junji nunca afrouxa a barra para passar.
- O setup aponta uma verificação faltando, como "no test command". Adicione a verificação real ao projeto, muitas vezes como uma fase própria com `/junji next`, e volte ao setup. O Yokai não inventa um script que passa sempre.
- O Yokai para em uma fase com aprovação. Esse é o padrão. Revise a fase e rode de novo com `--allow-gated` se aprovar.

## Próximas cartas

- [![](/art/verbs/refine-card.webp) refine · Ordenar as fases](/docs/junji/refine)
- [![](/art/verbs/next-card.webp) next · Executar a primeira fase](/docs/junji/next)
