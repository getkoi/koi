# Primeira execução

Do zero à primeira fase verificada: instale, cole uma mensagem no agente e confira o commit. Depois deixe o resto rodar sozinho.

Você precisa de um repositório Git com testes e do seu agente de código. Escolha uma mudança pequena, que você consiga conferir com os próprios olhos. Vai começar de um repositório vazio? Siga o [passo a passo](/docs/koi/greenfield).

## 1. Instale

Rode o instalador e depois `koi setup`, que põe a skill Junji no seu agente. [Instalação](/docs/koi/install) traz o comando.

<Clip name="getting-started" />

## 2. Cole uma mensagem

Abra o agente na raiz do repositório e cole a mensagem abaixo, trocando os trechos entre colchetes pelo problema e pelo resultado que você espera.

<StarterPrompt />

O agente examina o repositório e faz perguntas até a mudança ficar bem definida. Depois mostra um plano em fases, com as verificações de cada uma.

Aprove o plano e ele executa a primeira fase: implementa, roda as verificações, faz o commit e para.

## 3. Confira o commit

A primeira fase é a sua amostra. Leia o diff, a saída dos testes e o quadro:

```bash
git log -1 --stat
cat .koi/run/BOARD.json
```

O primeiro cartão deve mostrar `"status": "done"` com um resultado curto, e `nextAction` deve ser `/junji next`.

## 4. Deixe o resto rodar

Gostou do resultado? Envie no mesmo chat e vá fazer outra coisa:

```text
/junji goal
```

O agente executa cada fase restante em um subagente novo e confere as verificações antes de seguir. Ele só para, e mostra o motivo, em três casos: uma verificação falha, uma fase pede aprovação ou não sobra nenhuma fase.

O `goal` precisa de um agente com objetivos longos e subagentes. Sem isso, envie `/junji next` para cada fase. [Rodar sozinho](/docs/koi/autonomous) compara os caminhos.

## 5. Teste e encerre

Quando as fases terminarem, teste a mudança você mesmo.

- Faltou algo? `/junji iterate <pedido>` acrescenta fases.
- Ficou bom? `/junji consolidate` grava o documento final no repositório e remove `.koi/run/`.

## O mesmo caminho, verbo por verbo

A mensagem do passo 2 pede ao agente quatro verbos do Junji. Você também pode enviar cada um e parar entre eles:

| Verbo | O que faz |
| --- | --- |
| `/junji begin` | Cria `.koi/run/` e registra o que encontra: linguagens, comandos de build e de teste, skills. Não decide nada |
| `/junji plan <mudança>` | Faz perguntas até a mudança ficar bem definida. Depois escreve `PLAN.md` e a barra de verificação em `CONTEXT.md`: os comandos que toda fase precisa passar |
| `/junji refine` | Divide o plano em fases, salvas como cartões em `.koi/run/BOARD.json`, e marca com aprovação as irreversíveis |
| `/junji next` | Executa uma fase: escreve o plano da fase, implementa, roda todos os comandos da barra e faz o commit |

Um bom pedido para o `plan` diz o que muda e quando está pronto:

```text
/junji plan Adicionar exportação CSV à página de pedidos. Pronto quando o usuário consegue baixar todos os pedidos, inclusive das páginas seguintes, e o arquivo abre em uma planilha.
```

O [tutorial do Junji](/docs/junji/guide) percorre todos os verbos em uma execução.

## Passe as fases para o Yokai

O Yokai executa as mesmas fases fora do chat, com vários agentes, um juiz depois de cada mudança e teto de custo. Veja [o que o Yokai acrescenta](/docs/yokai#o-que-o-yokai-acrescenta-ao-junji).

Com o [Yokai instalado](/docs/koi/install#3-rode-o-koi-setup) e o [agente configurado](/docs/koi/agents), rode no mesmo repositório:

```bash
yokai setup --once
```

O assistente pede o agente, o modelo e o ambiente, abre as verificações para você revisar e termina em Start run. O `--once` executa uma única fase e para, para você conferir o primeiro commit. [Preparar um projeto](/docs/yokai/preparation) explica cada etapa.

Quando confiar no resultado, deixe o Yokai seguir até uma fase com aprovação, uma parada ou o fim do quadro:

```bash
yokai                   # executa as fases restantes com as configurações salvas
yokai --headless        # o mesmo, sem o cockpit
```

## O que pode dar errado

- O agente não para de perguntar. É de propósito: o `plan` para quando nenhuma pergunta aberta pode mudar a implementação. Responda, ou diga quais quer adiar.
- Uma verificação falha na primeira fase. A fase fica em `building` e nada entra em commit. Corrija a causa no mesmo chat, ou envie `/junji next` de novo. O Junji nunca afrouxa a barra para passar.
- O setup do Yokai aponta uma verificação faltando, como "no test command". Adicione a verificação real ao projeto, muitas vezes como uma fase própria, e volte ao setup. O Yokai não inventa um script que passa sempre.
- O Yokai para em uma fase com aprovação. Esse é o padrão. Revise a fase e rode de novo com `--allow-gated` se aprovar.

## Próximas cartas

- [![](/art/verbs/refine-card.webp) refine · Ordenar as fases](/docs/junji/refine)
- [![](/art/verbs/next-card.webp) next · Executar a primeira fase](/docs/junji/next)
