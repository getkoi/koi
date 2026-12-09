# Uma execução completa do Junji

Oito cartas, uma mudança: leve uma ideia pequena até a execução encerrada, usando só o Junji no chat do seu agente. Leva cerca de uma hora, quase toda respondendo perguntas e lendo resultados.

Cada verbo do Junji é uma carta. Neste guia você joga oito das doze, na ordem em que uma execução típica usa, em uma mudança real de um repositório que conhece. Você não vai precisar do Yokai.

Para jogar, você precisa de:

- A skill Junji instalada no seu agente de código. Veja [Instalar](/docs/koi/install).
- Um repositório Git sem alterações pendentes e com um comando de teste que passa hoje.
- Uma mudança que caiba em duas ou três fases. Uma opção nova, um campo novo em uma resposta de API ou uma página simples funcionam bem.

Os exemplos usam uma mudança só: criar um endpoint `/health` que devolve a versão do app. Troque pela sua mudança e pelas suas palavras.

<figure class="harvest-figure">
<figcaption>As três rodadas</figcaption>
<ol class="harvest-path">
<li><strong>Combine</strong><span>Com <code>begin</code>, <code>plan</code> e <code>refine</code>, você e o agente fecham o que muda e em quantas fases.</span></li>
<li><strong>Execute</strong><span>Com <code>next</code>, <code>brief</code> e <code>goal</code>, as fases viram commits verificados.</span></li>
<li><strong>Encerre</strong><span>Com <code>review</code> e <code>consolidate</code>, você revisa tudo e guarda o documento final.</span></li>
</ol>
</figure>

## 1. Examine o repositório

- [![](/art/verbs/begin-card.webp) begin · A carta de abertura](/docs/junji/begin)

Abra o agente na raiz do repositório e envie:

```text
/junji begin
```

O Junji cria `.koi/run/` e registra o que encontrou: linguagens, comandos de build e de teste, skills. Ele ainda não decide nada.

**Ponto de controle:** abra `.koi/run/CONTEXT.md`. Os comandos de build e de teste são os que você mesmo usa? Se algum estiver errado, avise o agente agora, porque todas as fases dependem deles.

## 2. Combine a mudança

- [![](/art/verbs/plan-card.webp) plan · A carta das perguntas](/docs/junji/plan)

Descreva a mudança e como saber que ela está pronta:

```text
/junji plan Criar um endpoint /health que devolve a versão do app. Pronto quando GET /health responder 200 com {"version": "<versão do package.json>"} e um teste cobrir isso.
```

O Junji faz perguntas até não sobrar nenhuma dúvida que mude a implementação. Responda cada uma. Se ainda não souber uma resposta, diga isso e peça para deixá-la para depois.

**Ponto de controle:** existem um `.koi/run/PLAN.md` e uma barra de verificação no `CONTEXT.md`. A barra é a lista de comandos que toda fase precisa passar.

Leia a barra com atenção. O Junji nunca afrouxa a barra para conseguir passar, então uma barra fraca gera fases fracas.

## 3. Divida em fases

- [![](/art/verbs/refine-card.webp) refine · A carta que monta o quadro](/docs/junji/refine)

```text
/junji refine
```

O Junji divide o plano em fases e grava cada uma como um cartão em `.koi/run/BOARD.json`. Uma mudança pequena costuma virar duas ou três fases, por exemplo "rota e handler" e "teste e documentação".

**Ponto de controle:** cada título de cartão termina em algo que dá para conferir. Se uma fase parecer grande demais, peça ao Junji para dividi-la.

## 4. Execute a primeira fase

- [![](/art/verbs/next-card.webp) next · A carta que você mais joga](/docs/junji/next)

```text
/junji next
```

Uma chamada executa uma fase: o Junji planeja, implementa, roda todos os comandos da barra e faz o commit. Ele nunca começa a fase seguinte.

Confira o resultado:

```bash
git log -1 --stat
cat .koi/run/BOARD.json
```

**Ponto de controle:** o primeiro cartão está com `"status": "done"` e um resumo curto, e `nextAction` é `/junji next`.

<details>
<summary>Um comando da barra falhou?</summary>

Nada foi para commit e a fase continua em `building`. Corrija a causa no mesmo chat ou rode `/junji next` de novo.

</details>

## 5. Veja o que já funciona

- [![](/art/verbs/brief-card.webp) brief · A carta que só responde](/docs/junji/brief)

```text
/junji brief
```

O Junji responde no chat em três blocos: o que o produto faz agora, os comandos para testar e o que ainda precisa de um olhar humano. Ele não grava nada.

**Ponto de controle:** rode os comandos que ele indicar e teste a mudança você mesmo.

**Desafio:** envie o `brief` em um chat novo. A resposta é a mesma, porque ela vem dos arquivos e não da conversa.

## 6. Deixe o resto rodar

- [![](/art/verbs/goal-card.webp) goal · A carta do piloto automático](/docs/junji/goal)

A primeira fase ficou como você esperava? Deixe as outras rodarem sozinhas:

```text
/junji goal
```

O agente executa cada fase restante em um subagente novo. Ele para e mostra o motivo quando uma verificação falha, quando uma fase pede aprovação ou quando o quadro termina.

<details>
<summary>O goal avisou que o seu agente não dá conta?</summary>

O `goal` precisa de objetivos longos e subagentes. Sem isso, envie `/junji next` uma vez por fase. O resultado é o mesmo.

</details>

## 7. Revise a branch inteira

- [![](/art/verbs/review-card.webp) review · A carta do segundo olhar](/docs/junji/review)

Com todas as fases em commit, peça uma revisão contra a sua branch principal:

```text
/junji review --base main
```

O Junji compara a branch com o plano e grava uma nota em `.koi/run/reviews/`. Correções obrigatórias viram fases novas no quadro.

**Ponto de controle:** leia o veredito. Se for Request changes, rode `/junji next` ou `/junji goal` até essas fases terminarem.

## 8. Encerre a execução

- [![](/art/verbs/consolidate-card.webp) consolidate · A carta final](/docs/junji/consolidate)

Teste a mudança uma última vez. Quando aceitar o resultado:

```text
/junji consolidate
```

O Junji mostra o documento que vai salvar na pasta de especificações do seu repositório. Leia e confirme.

**Ponto de controle:** o último commit traz um documento novo e remove `.koi/run/`. Os registros das fases continuam no histórico do Git.

## O placar

| Carta | O que ela deixou no repositório |
| --- | --- |
| `begin` | A pasta `.koi/run/` e os fatos do projeto no `CONTEXT.md` |
| `plan` | O `PLAN.md` e a barra de verificação |
| `refine` | As fases no `BOARD.json` |
| `next` | Um commit verificado |
| `brief` | Nada, porque só responde no chat |
| `goal` | Um commit por fase restante |
| `review` | Uma nota em `.koi/run/reviews/` |
| `consolidate` | O documento final, sem a `.koi/run/` |

O plano, as verificações e cada resultado ficaram no repositório o tempo todo. Por isso você poderia ter parado depois de qualquer carta e continuado em um chat novo.

Para a próxima partida:

- [Junji](/docs/junji) mostra as quatro cartas que ficaram na mão: `research`, `design`, `grill` e `iterate`.
- [Um projeto do zero](/guias/new-project) começa de um repositório vazio e entrega as fases ao Yokai.
- [Execução autônoma](/docs/koi/autonomous) roda as fases em um terminal, em um servidor ou na CI.
