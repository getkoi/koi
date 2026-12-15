# Uma run com o /koi

De um prompt colado até a mudança pronta, em uma conversa só: instale, diga a tarefa, aprove o plano, confira a primeira fase, escolha quem roda o resto e responda quando o koi parar.

Nesta run você fica em uma janela só: o chat do seu agente de código. Você cola um prompt, responde às perguntas do agente e aprova o que ele mostra. O agente instala o koi, planeja a mudança com o Junji, roda a primeira fase para você conferir e depois roda o resto, aqui ou com o Yokai.

Leve um repositório Git com testes, um agente de código instalado e com login feito, e uma mudança com um resultado que dê para conferir.

## 1. Cole o prompt

Abra o seu agente de código na raiz do repositório e cole:

<StartPrompt />

O agente lê o guia nesse endereço e começa pela instalação. Ele faz duas perguntas: se você quer o Yokai e quais agentes de código recebem as skills. Responda "o padrão" para instalar o Yokai e dar as skills a todos os agentes que o koi encontrar.

**Checkpoint:** o agente diz qual versão do koi instalou e para quais agentes, e `koi doctor` lista `koi` e `junji`.

<details>
<summary>O koi já está instalado?</summary>

Pule o prompt e digite `/koi` seguido da mudança que você quer. Se o agente não conhecer o `/koi`, rode `koi update` e reinicie o agente.

</details>

## 2. Diga o que você quer

O agente pergunta o que você quer mudar e que resultado espera ver. Responda as duas coisas. O resultado é o que as verificações do plano vão provar, então diga algo que dê para observar: um teste que passa, uma tela que funciona, um arquivo que some.

**Checkpoint:** o agente repete a mudança e o resultado com as suas palavras.

## 3. Aprove o plano

O agente analisa o repositório e faz perguntas até não sobrar nenhuma dúvida que mude a implementação. Depois mostra o plano: as fases, em ordem, e as verificações que provam cada uma. Leia as verificações antes das fases. Uma fase termina quando as verificações dela passam, então uma verificação fraca dá um resultado fraco.

Peça mudanças até o plano ficar certo e então aprove.

**Checkpoint:** `koi board status` lista as fases, todas `todo`.

<details>
<summary>As perguntas não acabam?</summary>

É de propósito: o planejamento só termina quando nenhuma dúvida em aberto muda a implementação. Responda, ou diga quais perguntas você quer deixar para depois.

</details>

## 4. Confira a primeira fase

O agente roda a primeira fase no chat: implementa, roda as verificações, faz o commit e para. Essa fase é a sua amostra. Leia o diff e a saída dos testes antes de deixar o resto rodar:

```bash
git log -1 --stat
koi board status
```

**Checkpoint:** um commit da primeira fase, e o quadro a mostra como `done`.

<details>
<summary>Uma verificação falhou?</summary>

Nada é commitado e a fase continua aberta. Diga ao agente o que você viu, ou peça para ele tentar de novo. Ele nunca enfraquece uma verificação para fazer passar.

</details>

## 5. Escolha quem roda o resto

O agente conta as fases que faltam e pergunta quem as roda. Ele recomenda uma de duas opções:

| Opção | O que acontece | O agente recomenda quando |
| --- | --- | --- |
| Esta conversa | `/junji goal` roda as fases uma por vez no chat. Nada para configurar | Faltam três fases ou menos |
| Yokai | Um processo separado roda cada fase e a verifica em disco, com recuperação e um teto de gasto opcional | Faltam mais, ou você quer sair de perto |

Com a primeira opção, a run continua no chat e este guia termina no passo 7.

**Checkpoint:** o agente diz qual opção vai seguir.

## 6. Configure o Yokai no chat

Se você escolheu o Yokai, o agente o prepara sem sair da conversa. Ele pergunta uma coisa por vez e mostra o que vai salvar antes de salvar:

1. **O agente que o Yokai dirige.** Ele lista os agentes de código prontos na sua máquina e os que pode instalar do registro. Se o que você escolher não tiver login feito, ele passa o comando de login e espera: o login é seu.
2. **O modelo.** Um modelo para todos os turnos, ou um modelo por tier de dificuldade.
3. **O ambiente.** A sua máquina, ou um sandbox.
4. **Um teto de gasto.** Um custo ou uma quantidade de tokens, ou nenhum.
5. **As verificações.** Ele propõe os scripts de sensor a partir da sua barra de verificação e pede Approve and test: as verificações rodam uma vez e só são salvas se todas passarem.

**Checkpoint:** `yokai doctor` não aponta nenhum erro, e `.koi/yokai.yml` guarda as escolhas que você fez.

## 7. Deixe rodar e responda quando parar

O agente inicia a execução em segundo plano e avisa a cada fase que termina. Você pode parar de olhar, mas deixe a máquina acordada: a execução é um processo nela.

A execução para quando precisa de você. O agente diz o motivo e o que precisa:

| A execução parou porque | O que o agente pede a você |
| --- | --- |
| Uma fase tem gate: faz algo que você marcou como dependente de aprovação | Um sim para aquela fase, e só para ela |
| O teto de gasto foi atingido | Se continua, e com qual teto |
| O agente que o Yokai dirige perdeu o login | Que você faça o login de novo |
| Uma fase não passou depois da recuperação | Nada de início: o agente lê o feedback e corrige a causa uma vez. Uma segunda falha da mesma fase vem para você |

**Checkpoint:** `koi board status` mostra todas as fases prontas, cada uma com o seu commit.

## 8. Feche o trabalho

Quando todas as fases estiverem prontas, o agente diz qual é a próxima ação do quadro. `/junji consolidate` escreve o documento final e remove a pasta de trabalho; `/junji review` revisa a mudança inteira antes. Essas duas são suas para enviar.

## Para onde ir depois

- [O comando /koi](/docs/koi/entry): o que ele faz em cada estado de um projeto.
- [Primeira execução](/guias/first-run): o mesmo caminho com os verbos do Junji digitados à mão.
- [Execução autônoma](/docs/koi/autonomous): `/junji goal` e Yokai comparados.
