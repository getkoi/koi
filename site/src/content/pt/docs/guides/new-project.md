# Um projeto do zero

De uma pasta vazia a um app funcionando: você configura o Yokai, planeja com o Junji, cria verificações reais na primeira fase e deixa o Yokai construir o resto.

Você vai construir o **Daylist**, um pequeno app de tarefas com React, Vite e TypeScript. Ele adiciona, conclui, filtra e apaga tarefas, guarda tudo no local storage e funciona pelo teclado. Não precisa de servidor nem de conta.

<figure class="harvest-figure">
<figcaption>As três etapas da construção</figcaption>
<ol class="harvest-path">
<li><strong>Combine</strong><span>Você escolhe o agente e define o app com o Junji. Passos 1 a 3.</span></li>
<li><strong>Prove</strong><span>A primeira fase cria o app e quatro verificações reais. Passo 4.</span></li>
<li><strong>Solte</strong><span>O Yokai revisa as verificações e constrói as outras fases. Passos 5 a 7.</span></li>
</ol>
</figure>

Os blocos marcados com **Terminal** rodam no seu shell. Os marcados com **Agente** são mensagens para o seu agente de código. Os comandos do Junji só funcionam no agente que tem a skill instalada.

## 1. Junte as ferramentas

Você precisa de Git, Node.js 24 LTS com npm e um agente de código que o Yokai aceite.

Instale o koi, a skill Junji e o `yokai` como em [Instalar](/docs/koi/install). Depois instale o agente e faça login, como em [Configurar o agente](/docs/koi/agents).

**Terminal:**

```bash
koi doctor
node --version
npm --version
```

Crie o repositório do app:

```bash
mkdir daylist
cd daylist
git init
```

Abra o agente de código nessa pasta. Se ele já estava aberto quando você rodou `koi setup`, recarregue as skills ou reinicie o agente.

**Ponto de controle:** o `koi doctor` não aponta nada faltando, e você está dentro de `daylist`.

## 2. Escolha o agente e o modelo

**Terminal, dentro de `daylist`:**

```bash
yokai setup
```

Faça estas escolhas:

1. Escolha **One model**.
2. Escolha **Agent** (`a`) e **Model** (`m`). Digite para buscar no menu de modelos, ou selecione **Agent default**.
3. Ponha **Environment** (`e`) em **Host**.
4. Escolha **Save settings** e depois **Save and exit**.

As setas para cima e para baixo mudam de campo, as laterais trocam as opções simples e o Enter seleciona. Clicar também funciona. Um modelo basta por enquanto, e [Agentes e modelos](/docs/yokai/models) mostra combinações para depois.

Com o Claude Code e o apelido Sonnet, por exemplo, o resultado equivale a:

```yaml
# .koi/yokai.yml: configurações relevantes, não o arquivo gerado completo
agent: claude
model: sonnet
sandbox:
  enabled: false
```

**Ponto de controle:** existe um `.koi/yokai.yml`, e o Yokai mostra a passagem para o Junji. Ainda não há plano nem verificações, então não há nada para executar.

<details>
<summary>Prefere uma sandbox?</summary>

No setup, selecione Docker sandbox ou Apple sandbox e escolha um nome para a imagem do projeto. Quando os arquivos do Junji existirem, o Yokai inspeciona o ambiente e propõe um Dockerfile. **Approve and build** salva a receita revisada, monta a imagem e substitui a sandbox com esse nome.

A imagem precisa ter Node, npm, o agente escolhido e as ferramentas que as verificações usam. Instale as dependências do projeto nesse ambiente antes de revisar os sensores, e nunca dentro dos scripts de sensor. Veja [Sandboxes](/docs/yokai/sandbox) e as [receitas de Node](/receitas). Trocar de ambiente pede uma nova revisão das verificações.

</details>

## 3. Defina o app com o Junji

**Agente:**

```text
/junji begin
```

O Junji cria `.koi/run/` e registra o que existe. Uma pasta vazia ainda não tem comandos de build, lint ou teste, e o levantamento deve dizer isso.

**Agente:**

```text
/junji plan Criar o Daylist, um app de tarefas local-first com React, Vite,
TypeScript e npm. O usuário pode adicionar, concluir, filtrar e apagar tarefas.
Guardar as tarefas no localStorage. Recusar títulos em branco, se recuperar de
dados salvos inválidos e permitir navegação pelo teclado, com controles
rotulados e foco visível.

Manter a interface compacta e legível em larguras de celular e de desktop.
Definir o design antes da implementação. Sem backend, login, sincronização
ou deploy.

A primeira fase deve criar o app e verificações com sentido. Preservar .git,
.koi e as skills instaladas ao gerar o projeto nesta pasta que não está vazia.
Usar ESLint, TypeScript, Vitest e React Testing Library. Os testes rodam uma
vez, sem modo watch. Não usar --passWithNoTests nem testes de faz de conta.

Registrar estes comandos de verificação, rodados na raiz do repositório:
npm run lint
npm run typecheck
npm run test
npm run build

Registrar que a fase de bootstrap cria esses comandos, que ainda não existem.
Todos precisam passar antes de a fase terminar. As fases seguintes mantêm a
barra inteira verde. A entrega final é specs/daylist.md mais instruções no
README sobre desenvolvimento, verificações e como o app guarda os dados.
```

Responda às perguntas do Junji e revise o plano. Ele deve definir o comportamento das tarefas, a recuperação dos dados salvos, o uso pelo teclado, o design e a verificação.

**Agente:**

```text
/junji refine
```

Se a divisão vier larga demais, peça fases parecidas com estas:

| Fase | O que entrega | O que os testes cobrem |
| --- | --- | --- |
| P0, Bootstrap | A base do app, as ferramentas e os quatro comandos de verificação | O título e o campo de tarefa rotulado aparecem |
| P1, Tarefas | Adicionar, concluir, apagar e filtrar | Título em branco e cada mudança de estado |
| P2, Persistência | Local storage, recarga e recuperação de dados malformados | Valores salvos válidos, ausentes e inválidos |
| P3, Acabamento | Layout responsivo, revisão de teclado e foco, README | Os testes de regressão que faltam |

**Ponto de controle:** cada cartão em `.koi/run/BOARD.json` diz com clareza quando a fase termina. Onde um teste não consegue provar o design, a revisão humana está escrita no cartão.

## 4. Crie as verificações reais

**Agente:**

```text
/junji next
```

O Junji implementa só a P0, roda a barra inteira e faz o commit. O `package.json` fica com scripts equivalentes a estes:

```json
{
  "scripts": {
    "dev": "vite",
    "lint": "eslint . --max-warnings 0",
    "typecheck": "tsc -b --pretty false",
    "test": "vitest run",
    "build": "vite build"
  }
}
```

O teste inicial precisa afirmar um comportamento real do app, como o título acessível e o campo de tarefa. As fases seguintes acrescentam testes conforme o comportamento aparece.

**Terminal:**

```bash
npm run lint
npm run typecheck
npm run test
npm run build
git log -1 --oneline
git status --short
```

**Ponto de controle:** os quatro comandos passam, o cartão da P0 mostra `"status": "done"` e o commit de bootstrap existe.

Algum comando falhou? Volte ao agente e conserte a P0 antes de seguir. A fase de bootstrap não tem desconto na verificação.

## 5. Revise as verificações e solte uma fase

**Terminal:**

```bash
yokai setup --once
```

As escolhas salvas já vêm preenchidas. O assistente passa por quatro paradas:

1. **Configuração.** Confirme **One model** e escolha **Save and continue**. O Yokai inspeciona o ambiente e propõe sensores baseados nos scripts do seu `package.json`.
2. **Verificações.** Selecione cada sensor para ver o script, a origem, a cobertura e os pré-requisitos. **Review notes** mostra a barra, as lacunas e as exclusões. Depois escolha **Approve and test**.
3. **Fases.** **Review phases** mostra o tier proposto e o motivo para cada fase restante. Use **Details** para editar e escolha **Approve and continue**.
4. **Início.** Em **Review and start**, revise os quatro resumos e escolha **Start run**.

Um sensor de lint deve ser um invólucro pequeno como este:

```bash
#!/usr/bin/env bash
set -euo pipefail
exec npm run lint
```

O Yokai roda os sensores na raiz do repositório. Um sensor chama uma verificação que já existe. Ele não instala dependências, não cria testes que faltam e não devolve sucesso sem conferir nada.

No **Approve and test**, o Yokai roda cópias temporárias no ambiente escolhido. Ele só salva o gate revisado se todas as verificações passarem.

**Ponto de controle:** como você usou `--once`, o Yokai executa uma fase e para. O projeto fica assim:

```text
.koi/
  yokai.yml                 configurações reutilizáveis e dados do gate revisado
  sensors/                  invólucros dos quatro comandos do projeto
  run/
    CONTEXT.md              fatos, pré-requisitos e barra de verificação
    PLAN.md                 escopo e design combinados
    METHOD.md               o método do projeto
    BOARD.json              próxima ação, cartões das fases e tiers revisados
    NOTES.md                decisões que as próximas fases precisam conhecer
    phases/                 planos e resultados das fases
```

## 6. Confira e deixe rodar

O Yokai executa Plan, Build e Seal e depois confere o resultado no disco. Uma fase só conta como pronta com o cartão em `done`, um commit novo, o gate verde e a árvore limpa. [Como uma fase roda](/docs/architecture/phases) explica cada etapa.

Use o controle **View** do cockpit para ver Sessions e Deliverable. Depois de sair, confira:

```bash
git log -2 --oneline
git show --stat HEAD
npm run test
```

O commit está certo? Deixe as outras fases rodarem sozinhas:

```bash
yokai
```

O Yokai executa fase após fase até uma fase com aprovação, uma parada ou o fim do quadro, e mostra o motivo quando para. Você não precisa vigiar. Para rodar sem o cockpit, em um servidor ou na CI, veja [Execução autônoma](/docs/koi/autonomous).

<details>
<summary>Uma verificação falhou ou a execução parou?</summary>

- **No setup:** selecione o sensor que falhou e leia a saída. Corrija um defeito do script ou do ambiente e revise de novo. Uma falha real do app pede uma correção no produto, e a verificação fica.
- **Durante o Build:** o Yokai registra o feedback e pode rodar correção ou recuperação dentro dos limites configurados. Leia a falha antes de mexer nos limites.
- **Depois de apertar Stop:** use Resume (`r`) quando o cockpit oferecer.
- **Depois de fechar o terminal:** rode `yokai` de novo no mesmo repositório. Ele lê a pasta de trabalho e continua da fase registrada.
- **Em uma fase com aprovação:** revise primeiro a ação pedida. O setup não autoriza essa ação. Siga as diretrizes do projeto e [Rodar as fases](/docs/yokai/run).

O `yokai doctor --probe` diagnostica as ferramentas e o acesso do agente. [Problemas na execução](/docs/yokai/troubleshooting) cobre falhas específicas.

</details>

## 7. Teste o app e encerre

Com todas as fases prontas, rode `npm run dev` e abra o endereço que o Vite mostrar. Agora brinque com o que você construiu:

1. Adicione uma tarefa e conclua.
2. Filtre a lista.
3. Recarregue a página e veja a tarefa ainda lá.
4. Apague a tarefa.
5. Repita tudo só com o teclado e em uma janela estreita.

Faltou algo? Envie `/junji iterate` com um pedido concreto. Ele acrescenta fases, e você volta ao `yokai setup` para avaliar o trabalho novo antes de executar.

Ficou pronto? Saia do Yokai e volte ao agente:

```text
/junji consolidate
```

Revise e confirme a proposta. O Junji grava `specs/daylist.md`, confere se o documento bate com o trabalho feito e remove `.koi/run/` em um commit.

## O que você construiu

| Ficou no repositório | Para que serve |
| --- | --- |
| O Daylist funcionando | O app, com um commit por fase verificada |
| Quatro verificações que passam | Lint, tipos, testes e build |
| `specs/daylist.md` e o README | A especificação e as instruções do projeto |
| `.koi/yokai.yml` e `.koi/sensors/` | A configuração e os sensores, prontos para o próximo trabalho |

No próximo trabalho, comece por `/junji begin`. A configuração salva continua valendo, e você só revisa as verificações que mudarem.

## Próximas cartas

- [![](/art/verbs/begin-card.webp) begin · Examinar o repositório novo](/docs/junji/begin)
- [![](/art/verbs/plan-card.webp) plan · Planejar o primeiro teste](/docs/junji/plan)
