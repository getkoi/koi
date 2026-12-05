# Tutorial: uma execução completa do Junji

Leve uma mudança pequena da ideia até a execução encerrada, usando só o Junji no chat do seu agente. Leva cerca de uma hora, quase toda respondendo perguntas e lendo resultados.

Neste tutorial você faz uma mudança pequena e real em um repositório que conhece, da primeira pergunta ao documento final. Você vai usar oito dos doze verbos do Junji, na ordem em que uma execução típica usa. Você não vai precisar do Yokai.

Você precisa de:

- A skill Junji instalada no seu agente de código. Veja [Instalar](/docs/koi/install).
- Um repositório Git sem alterações pendentes e com um comando de teste que passa hoje.
- Uma mudança pequena o bastante para terminar em duas ou três fases. Uma opção nova, um campo novo em uma resposta de API ou uma página simples funcionam bem.

Os exemplos usam uma mudança só: criar um endpoint `/health` que devolve a versão do app. Use a sua mudança e as suas palavras.

## 1. Examine o repositório

Abra o agente na raiz do repositório e envie:

```text
/junji begin
```

O Junji cria `.koi/run/` e registra o que encontrou: linguagens, comandos de build e de teste, skills. Ele ainda não decide nada.

Abra `.koi/run/CONTEXT.md`. Confira se os comandos de build e de teste são os que você mesmo usa. Se algum estiver errado, avise o agente agora. Todas as fases seguintes dependem desses comandos.

## 2. Combine a mudança

Descreva a mudança e como saber que ela está pronta:

```text
/junji plan Criar um endpoint /health que devolve a versão do app. Pronto quando GET /health responder 200 com {"version": "<versão do package.json>"} e um teste cobrir isso.
```

O Junji faz perguntas até não sobrar nenhuma dúvida que mude a implementação. Responda cada uma. Se ainda não souber uma resposta, diga isso e peça para deixá-la para depois.

Quando ele terminar, abra `.koi/run/PLAN.md` e a barra de verificação em `CONTEXT.md`. A barra é a lista de comandos que toda fase precisa passar. Leia com atenção. O Junji nunca afrouxa a barra para conseguir passar, então uma barra fraca gera fases fracas.

## 3. Divida em fases

```text
/junji refine
```

O Junji divide o plano em fases e as grava como cartões em `.koi/run/BOARD.json`. Uma mudança pequena costuma virar duas ou três fases, por exemplo "rota e handler" e "teste e documentação".

Leia os títulos dos cartões. Cada fase deve terminar com algo que dá para conferir. Se uma parecer grande demais, peça ao Junji para dividi-la.

## 4. Execute a primeira fase

```text
/junji next
```

Uma chamada executa uma fase: o Junji planeja, implementa, roda todos os comandos da barra e faz o commit. Ele nunca começa a fase seguinte.

Confira o resultado:

```bash
git log -1 --stat
cat .koi/run/BOARD.json
```

O primeiro cartão deve estar com `"status": "done"` e um resumo curto, e `nextAction` deve ser `/junji next`. Se algum comando da barra falhou, nada foi commitado e a fase continua em `building`. Corrija a causa no mesmo chat ou rode `/junji next` de novo.

## 5. Veja o que já funciona

```text
/junji brief
```

O Junji responde no chat em três blocos: o que o produto faz agora, os comandos para testar e o que ainda precisa de um olhar humano. Ele não grava nada. Rode os comandos que ele indicar e teste a mudança você mesmo.

## 6. Deixe o resto rodar

Se a primeira fase ficou como você esperava, deixe as fases restantes rodarem sozinhas:

```text
/junji goal
```

O agente executa cada fase restante em um subagente novo. Ele para quando uma verificação falha, quando uma fase pede aprovação ou quando o quadro termina, e mostra o motivo. Se o seu agente não suporta objetivos longos ou subagentes, o `goal` avisa; nesse caso, envie `/junji next` uma vez por fase.

## 7. Revise a branch inteira

Com todas as fases commitadas, peça uma revisão comparando com a sua branch principal:

```text
/junji review --base main
```

O Junji compara a branch com o plano e grava uma nota em `.koi/run/reviews/`. Correções obrigatórias viram fases novas no quadro. Se o veredito for Request changes, rode `/junji next` (ou `/junji goal`) até essas fases terminarem.

## 8. Encerre a execução

Teste a mudança uma última vez. Quando aceitar o resultado:

```text
/junji consolidate
```

O Junji mostra o documento que vai salvar na pasta de especificações do seu repositório. Leia e confirme. Depois confira o commit: um documento novo e `.koi/run/` removida. Os registros das fases continuam no histórico do Git.

## O que você fez

Você levou uma mudança da ideia até a execução encerrada: `begin`, `plan`, `refine`, `next`, `brief`, `goal`, `review` e `consolidate`. O plano, as verificações e cada resultado ficaram no repositório o tempo todo, então você poderia ter parado depois de qualquer passo e continuado em um chat novo.

Próximos passos:

- [Rodar sozinho](/docs/koi/autonomous) para executar fases em um terminal, em um servidor ou na CI.
- [Passo a passo: um projeto novo](/docs/koi/greenfield) para começar de um repositório vazio e entregar as fases ao Yokai.
- [Junji](/docs/junji) para ver todos os verbos, incluindo os quatro que este tutorial não usou: `research`, `design`, `grill` e `iterate`.
