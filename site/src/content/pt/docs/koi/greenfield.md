# Passo a passo: um projeto novo

Crie um pequeno app de tarefas em TypeScript a partir de um repositório vazio. Você configura o Yokai, planeja com o Junji, cria verificações reais na primeira fase, deixa o Yokai executar o resto e consolida.

Crie o **Daylist**, um pequeno app de tarefas com React, Vite e TypeScript. Você começa com um repositório vazio e termina com um app funcionando, commits verificados e uma especificação durável do projeto.

O app adiciona, conclui, filtra e apaga tarefas. Ele guarda as tarefas no armazenamento local, funciona pelo teclado e trata entrada vazia e dados salvos inválidos. Não precisa de servidor nem de conta.

## O caminho

1. Configure um agente e um modelo com `yokai setup`.
2. Use o Junji para definir o app e as fases.
3. Rode a fase de bootstrap com `/junji next` para criar as verificações reais do projeto.
4. Deixe o Yokai revisar essas verificações e conduzir as fases restantes.
5. Confira o resultado e consolide o trabalho.

Blocos **Terminal** rodam no seu shell. Blocos **Agente de código** são mensagens para o seu agente. Os comandos do Junji funcionam no agente que tem a skill instalada. Eles não são comandos de shell.

## 1. Instale as ferramentas

Você precisa do Git, do Node.js 24 LTS com npm e de um agente de código compatível. Instale o Claude Code, o Codex, o Cursor CLI, o OpenCode ou o Google Antigravity e faça login. O [guia de login dos agentes](/docs/yokai/cli#login-dos-agentes) lista os comandos. Depois, instale o koi (Koi 1.0 alpha):

**Terminal:**

<!-- x-release-please-start-version -->
```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.12/koi-installer.sh | sh
```
<!-- x-release-please-end -->

Em seguida, deixe o `koi setup` instalar a skill Junji para o seu agente e o driver `yokai`, os dois na mesma versão:

```bash
koi setup
```

Confira as ferramentas:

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

Abra o agente de código nesta pasta. Se ele já estava aberto quando você rodou o `koi setup`, recarregue as skills ou reinicie o agente.

## 2. Configure uma vez

**Terminal, dentro de `daylist`:**

```bash
yokai setup
```

Escolha **One model** e depois **Agent** (`a`) e **Model** (`m`). Digite para buscar no menu de modelos do agente, ou selecione **Agent default**. Para este passo a passo, ponha **Environment** (`e`) em **Host**. As setas para cima e para baixo trocam de campo, as setas laterais mudam escolhas simples e Enter seleciona. Você também pode clicar em cada campo. Um modelo basta. O [guia de modelos](/docs/yokai/models) traz mapeamentos de tiers equilibrados e econômicos para depois.

Escolha **Save settings** e depois **Save and exit**. O Yokai salva `.koi/yokai.yml` e mostra a passagem para o Junji. O repositório ainda não tem plano nem verificações executáveis, então não há execução para começar.

Por exemplo, escolher o Claude Code e o alias Sonnet gera preferências equivalentes a:

```yaml
# .koi/yokai.yml: configurações relevantes, não o arquivo gerado completo
agent: claude
model: sonnet
sandbox:
  enabled: false
```

Use um ID de modelo que o seu agente realmente oferece. O Yokai também pode gravar listas de tiers explícitas quando você muda a escolha simples de agente e modelo. No começo, essas listas usam o mesmo modelo escolhido.

<details>
<summary>Prefere uma sandbox?</summary>

No setup, selecione Docker sandbox ou Apple sandbox e escolha um nome para a imagem do projeto. O setup só de runtime salva essa escolha. Quando os arquivos do Junji existirem, o Yokai pode inspecionar o ambiente e propor um Dockerfile. **Approve and build** salva a receita revisada, faz o build da imagem e substitui a sandbox nomeada.

A imagem precisa ter Node, npm, o agente de código escolhido e as ferramentas que as verificações usam. Instale as dependências do projeto nesse ambiente antes de revisar os sensores. Deixe a instalação de dependências fora dos scripts de sensor. Siga a [configuração da sandbox](/docs/yokai/sandbox) e as [receitas de Node](/receitas). Trocar de ambiente exige uma nova revisão de fumaça das verificações existentes.

</details>

## 3. Defina o projeto com o Junji

**Agente de código:**

```text
/junji begin
```

O Junji cria `.koi/run/` e registra o que existe. Um app vazio ainda não tem comandos de build, lint ou teste, e o levantamento deve dizer isso. As preferências salvas do Yokai continuam na pasta do projeto.

**Agente de código:**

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

Responda às perguntas do Junji e revise o plano. Ele deve definir o comportamento das tarefas, a recuperação do armazenamento, as interações pelo teclado, o design e a verificação. O planejamento cria documentos. A fase de bootstrap cria o app e os comandos.

**Agente de código:**

```text
/junji refine
```

Se a divisão proposta for ampla demais, peça fases parecidas com estas:

- P0, Bootstrap: estrutura do app, ferramentas, os quatro comandos de verificação reais e um teste que renderiza o título e o campo de tarefa rotulado.
- P1, Comportamento das tarefas: adicionar, concluir, apagar e filtrar, com testes para entrada vazia e para cada mudança de estado.
- P2, Persistência: armazenamento local, comportamento ao recarregar e recuperação de dados malformados, com testes para valores salvos válidos, ausentes e inválidos.
- P3, Acabamento: layout responsivo, revisão de teclado e foco, testes de regressão restantes e README.

Confira se cada cartão em `.koi/run/BOARD.json` tem uma condição de conclusão clara. Deixe explícita a revisão visual humana onde as verificações automáticas não conseguem provar o design. Os tiers de modelo do Yokai entram nos cartões depois, durante o setup.

## 4. Crie as verificações reais

**Agente de código:**

```text
/junji next
```

O Junji implementa só a P0, roda a barra de verificação inteira e faz o commit. O `package.json` resultante deve ter scripts equivalentes a:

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

O app precisa das dependências correspondentes, dos arquivos de projeto do TypeScript, da configuração do ESLint e do ambiente DOM do Vitest. O Junji cuida disso na P0. O teste inicial deve verificar um comportamento real do app, como o título acessível e o campo de tarefa. As fases seguintes acrescentam testes à medida que o comportamento aparece.

**Terminal, confira o bootstrap:**

```bash
npm run lint
npm run typecheck
npm run test
npm run build
git log -1 --oneline
git status --short
```

**Ponto de controle:** os quatro comandos passam, o cartão da P0 mostra `"status": "done"` e o commit de bootstrap existe. Se um comando falhar, volte ao agente e corrija a P0 antes de passar o resto para o Yokai. O bootstrap não tem isenção de verificação.

## 5. Revise as verificações e execute uma fase

**Terminal:**

```bash
yokai setup --once
```

O estilo de modelo e o runtime salvos já vêm preenchidos. Confirme **One model** e escolha **Save and continue**. O Yokai inspeciona o ambiente escolhido e propõe sensores baseados nos scripts reais do seu pacote.

Selecione cada linha de sensor para ver o script exato, a origem, a cobertura e os pré-requisitos. Use **Review notes** para ver a barra de verificação, as lacunas e as exclusões. Um sensor de lint deve ser um invólucro pequeno como este:

```bash
#!/usr/bin/env bash
set -euo pipefail
exec npm run lint
```

O Yokai roda os sensores na raiz do repositório. Um sensor deve chamar uma verificação que já existe. Ele não deve instalar dependências, implementar testes que faltam nem retornar sucesso sempre.

Escolha **Approve and test**. O Yokai roda cópias temporárias no ambiente escolhido e só salva o gate revisado inteiro se todas as verificações passarem. Verificações que faltam e comandos que falham continuam visíveis.

Em seguida, **Review phases** mostra o tier proposto e o motivo para cada fase restante. Selecione cada linha para revisar. Use **Details** para editar as escolhas. No Daylist, essas fases compartilham o mesmo app e o mesmo modelo de estado. Escolha **Approve and continue** para salvar as avaliações e conferir se está tudo pronto. Avaliações novas ou editadas sempre pedem essa confirmação.

Em **Review and start**, revise os quatro resumos. Clique em um resumo ou em uma etapa da linha do tempo para voltar. Só olhar não muda as suas escolhas. Uma pequena Kitsune e o tempo decorrido aparecem enquanto há trabalho rodando, com a saída em Details. Escolha **Start run** quando estiver pronto. Como você usou `--once`, o Yokai conduz uma fase restante e para de avançar, para você conferir. **Save and exit** guarda as configurações sem iniciar nenhuma fase.

Depois da preparação, o projeto tem:

```text
.koi/
  yokai.yml                 runtime reutilizável e metadados do gate revisado
  sensors/                  invólucros para os quatro comandos do projeto
  run/
    CONTEXT.md              fatos, pré-requisitos e barra de verificação
    PLAN.md                  escopo e design combinados
    METHOD.md                o método do projeto
    BOARD.json               próxima ação, cartões das fases e tiers revisados
    NOTES.md                 decisões que seguem adiante
    phases/                  planos e resultados das fases conforme o trabalho anda
```

## 6. Confira e continue

O Yokai roda Plan, Build e Seal e depois verifica o resultado no disco. Uma fase só conta como concluída quando o cartão está `done`, existe um commit novo, o gate passa e a árvore está limpa. [Como o Yokai executa uma fase](/docs/architecture/phases) explica cada passo.

Use o controle **View** do cockpit para ver Sessions e Deliverable. Depois de sair, confira:

```bash
git log -2 --oneline
git show --stat HEAD
npm run test
```

Se o commit estiver certo, deixe as fases restantes rodando sozinhas:

```bash
yokai
```

Um projeto preparado entra direto no cockpit. **Setup** (`p`) fica sempre disponível no rodapé. Enquanto uma fase roda, ele guarda as mudanças de configuração para o fim da fase. Você também pode sair e usar `yokai setup` no terminal.

O Yokai executa uma fase depois da outra até uma fase com aprovação, uma parada ou o fim do quadro, e para ali mostrando o motivo. Você não precisa ficar olhando. Para rodar sem o cockpit, num servidor ou no CI, veja [Rodar sozinho](/docs/koi/autonomous).

<details>
<summary>E se uma verificação falhar ou a execução parar?</summary>

- **Durante o setup:** selecione o sensor que falhou e leia a saída. Corrija o defeito do script ou do ambiente e revise e teste de novo. Uma falha real do app pede uma correção no produto. Mantenha a verificação.
- **Durante o Build:** o Yokai registra o feedback e pode fazer correção ou recuperação dentro dos limites configurados. Entenda a falha antes de mudar esses limites.
- **Depois de apertar Stop:** use Resume (`r`) quando o cockpit oferecer.
- **Depois de fechar o terminal:** rode `yokai` de novo no mesmo repositório. Ele lê a pasta de trabalho atual e continua a partir do estado registrado da fase.
- **Em uma fase com aprovação:** revise primeiro a ação pedida. O setup não a autoriza. Siga as diretrizes permanentes do projeto e os [controles de execução](/docs/yokai/run).

Use `yokai doctor --probe` para diagnosticar as ferramentas e o acesso ao agente. Veja o [diagnóstico](/docs/yokai/troubleshooting) para falhas específicas de início e de recuperação.

</details>

## 7. Confira o app e consolide

Quando todas as fases terminarem, rode `npm run dev` e abra a URL que o Vite mostra. Adicione uma tarefa, conclua, filtre, recarregue a página e apague. Repita o caminho principal pelo teclado e confira uma tela estreita. Faça as revisões humanas registradas.

Se o resultado precisar de mais trabalho, use `/junji iterate` com um pedido concreto. Ele acrescenta fases. Depois, volte ao `yokai setup` para avaliar o trabalho novo antes de executar.

Quando o resultado estiver completo, saia do Yokai e volte ao agente de código:

```text
/junji consolidate
```

Revise e confirme a consolidação proposta. O Junji grava `specs/daylist.md`, confere se a entrega bate com o trabalho concluído e remove `.koi/run/` em um commit. As configurações duráveis, os sensores e a receita opcional de sandbox continuam em `.koi/` para o próximo trabalho.

**Pronto:** um app funcionando, verificações passando, um commit por fase verificada, um README e uma especificação do projeto. No próximo trabalho, comece com `/junji begin`. Reaproveite o runtime salvo e revise as verificações que mudaram.

## Próximas cartas

- [![](/art/verbs/begin-card.webp) begin · Examinar o repositório novo](/docs/junji/begin)
- [![](/art/verbs/plan-card.webp) plan · Planejar o primeiro teste](/docs/junji/plan)
