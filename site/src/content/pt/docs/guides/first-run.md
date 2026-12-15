# Primeira execução

Sua primeira missão com o Koi: o agente planeja uma mudança pequena, executa a primeira fase e prova que ela funciona. Depois o resto roda sozinho.

Para esta missão, leve três coisas: um repositório Git com testes, o seu agente de código e uma mudança pequena, que dê para conferir com os próprios olhos. Vai começar de um repositório vazio? Siga [Um projeto do zero](/guias/new-project).

<figure class="harvest-figure">
<figcaption>O mapa da missão</figcaption>
<ol class="harvest-path">
<li><strong>Prepare</strong><span>Instale o koi e cole uma mensagem no agente. Passos 1 e 2.</span></li>
<li><strong>Confira</strong><span>Leia o primeiro commit e decida se confia no resultado. Passo 3.</span></li>
<li><strong>Solte</strong><span>Deixe as outras fases rodarem, teste e encerre. Passos 4 e 5.</span></li>
</ol>
</figure>

## 1. Instale

Cole isto no seu agente de código. Ele pergunta o que instalar, instala o koi e a skill Junji e confere o resultado:

<InstallPrompt />

Reinicie o agente em seguida para ele carregar a skill. Para instalar à mão, rode o instalador e depois `koi setup`; [Instalar](/docs/koi/install) traz o comando.

<Clip name="getting-started" />

**Ponto de controle:** o `koi doctor` lista o koi e a skill Junji do seu agente, como na gravação.

## 2. Cole uma mensagem

Abra o agente na raiz do repositório e cole a mensagem abaixo. Troque os trechos entre colchetes pelo problema e pelo resultado que você espera.

<StarterPrompt />

O agente examina o repositório e faz perguntas até a mudança ficar bem definida. Depois mostra um plano em fases, com as verificações de cada uma. Aprove o plano e ele executa a primeira fase: implementa, roda as verificações, faz o commit e para.

**Ponto de controle:** o agente parou sozinho depois de um commit.

<details>
<summary>O agente não para de perguntar?</summary>

É de propósito. O planejamento só termina quando nenhuma pergunta aberta pode mudar a implementação. Responda, ou diga quais perguntas quer adiar.

</details>

## 3. Confira o commit

A primeira fase é a sua amostra. Leia o diff, a saída dos testes e o quadro:

```bash
git log -1 --stat
cat .koi/run/BOARD.json
```

**Ponto de controle:** o primeiro cartão mostra `"status": "done"` com um resultado curto, e `nextAction` é `/junji next`.

<details>
<summary>Uma verificação falhou?</summary>

A fase fica em `building` e nada entra em commit. Corrija a causa no mesmo chat, ou envie `/junji next` de novo. O Junji nunca afrouxa a barra de verificação para passar.

</details>

**Desafio:** feche o chat, abra outro e envie `/junji brief`. O agente conta o que já funciona sem lembrar de nada da conversa anterior, porque tudo está gravado em `.koi/run/`.

## 4. Deixe o resto rodar

Gostou da amostra? Envie no mesmo chat e vá fazer outra coisa:

```text
/junji goal
```

O agente executa cada fase restante em um subagente novo e confere as verificações antes de seguir. Ele só para, e mostra o motivo, em três casos:

- uma verificação falha
- uma fase pede aprovação
- não sobra nenhuma fase

O `goal` precisa de um agente com objetivos longos e subagentes. Sem isso, envie `/junji next` para cada fase. [Execução autônoma](/docs/koi/autonomous) compara os caminhos.

## 5. Teste e encerre

Quando as fases terminarem, teste a mudança você mesmo. Depois escolha:

| Como ficou | O que enviar | O que acontece |
| --- | --- | --- |
| Faltou algo | `/junji iterate <pedido>` | O Junji acrescenta fases ao quadro |
| Ficou bom | `/junji consolidate` | O Junji grava o documento final no repositório e remove `.koi/run/` |

**Missão cumprida:** uma mudança planejada, verificada fase por fase e documentada, sem você vigiar o agente.

## Fase bônus: jogue verbo por verbo

A mensagem do passo 2 pede ao agente quatro verbos do Junji de uma vez. Você também pode enviar um por vez e parar entre eles:

| Verbo | O que faz |
| --- | --- |
| `/junji begin` | Cria `.koi/run/` e registra o que encontra: linguagens, comandos de build e de teste, skills. Não decide nada |
| `/junji plan <mudança>` | Faz perguntas até a mudança ficar bem definida. Depois escreve o `PLAN.md` e a barra de verificação no `CONTEXT.md`, que são os comandos que toda fase precisa passar |
| `/junji refine` | Divide o plano em fases, salvas como cartões em `.koi/run/BOARD.json`, e marca com aprovação as irreversíveis |
| `/junji next` | Executa uma fase: escreve o plano da fase, implementa, roda todos os comandos da barra e faz o commit |

Um bom pedido para o `plan` diz o que muda e quando está pronto:

```text
/junji plan Adicionar exportação CSV à página de pedidos. Pronto quando o usuário consegue baixar todos os pedidos, inclusive das páginas seguintes, e o arquivo abre em uma planilha.
```

[Uma execução completa do Junji](/guias/junji-run) percorre oito verbos em uma mudança só.

## Fase bônus: passe as fases para o Yokai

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

<details>
<summary>O setup aponta uma verificação faltando?</summary>

Uma mensagem como "no test command" pede uma verificação real no projeto. Adicione essa verificação, muitas vezes como uma fase própria, e volte ao setup. O Yokai não inventa um script que passa sempre.

</details>

<details>
<summary>O Yokai parou em uma fase com aprovação?</summary>

Esse é o padrão. Revise a fase e rode de novo com `--allow-gated` se aprovar.

</details>

## Próximas cartas

- [![](/art/verbs/refine-card.webp) refine · Ordenar as fases](/docs/junji/refine)
- [![](/art/verbs/next-card.webp) next · Executar a primeira fase](/docs/junji/next)
