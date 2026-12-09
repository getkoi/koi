# Delegar a outro agente

Envie um prompt a outro agente de código com yokai turn: escolha o agente e o modelo, escreva o prompt, espere um arquivo gerado e confira o resultado você mesmo.

Você está trabalhando em um agente de código e quer que outro faça algo: gerar uma imagem, fazer uma mudança ou dar uma segunda opinião. O `yokai turn` envia um prompt a um agente e mostra o que ele faz.

Ele roda fora de qualquer execução, então não precisa de projeto preparado, e não há gate, sensor, juiz nem commit. O outro agente começa sem nada da sua conversa, age sem pedir confirmação e pode editar o repositório. Nada confere o trabalho dele, então quem confere é você.

## 1. Escolha o agente e o modelo

```bash
yokai turn --list          # os agentes, e se cada um está instalado
yokai turn --list codex    # os modelos desse agente; * marca o padrão
```

`--list <agente>` inicia o agente para pedir os modelos e não envia prompt. Passe um ID da lista em `--model`, ou deixe sem para usar o padrão.

## 2. Envie o prompt

Rode na raiz do repositório. Diga o que fazer, quais arquivos entram e o que relatar no fim.

```bash
yokai turn codex "Renomeie o tipo Order para Purchase em src/ e ajuste as chamadas. Liste os arquivos que mudou."
```

Um prompt longo vai pelo stdin com `-`. O stdin passa a ser o prompt inteiro, então ponha as instruções antes do material:

```bash
{ echo "Revise este diff em busca de bugs. Não edite nenhum arquivo."; git diff --staged; } | yokai turn claude -
```

### Espere um arquivo gerado

Alguns agentes terminam uma imagem depois que o turno acabou. Dê o nome do arquivo de saída no prompt e passe o mesmo caminho em `--wait-for`, e o Yokai mantém o agente aberto até o arquivo existir.

```bash
yokai turn opencode --wait-for koi.png "Gere uma carpa em aquarela, 1024x1024, com a sua ferramenta de imagem. Salve como koi.png."
```

O arquivo precisa ser novo ou ter mudado, e não pode estar vazio. `--wait-timeout <segundos>` limita a espera, com padrão de 300. Enquanto espera, o stderr mostra `turn ended; waiting for <arquivo>`.

## 3. Confira o resultado

| Você pediu | Como conferir |
| --- | --- |
| Uma mudança | Comece com o `git status` limpo, depois leia o `git diff` e rode as verificações do projeto. Fora de um repositório Git, peça ao agente a lista dos arquivos que mudou e leia cada um |
| Uma revisão | O `git status` não mostra mudança. Trate os achados como mais uma opinião |
| Uma imagem | Abra o arquivo |

Leia o texto do agente mesmo com código de saída `0`, porque uma recusa ou um erro de conta chega como texto. Se o modelo padrão falhar na sua conta, escolha outro no `--list`.

[Comandos do Yokai](/docs/yokai/cli#um-turno-fora-de-uma-execução) lista todas as flags e os códigos de saída.

## A partir do seu agente

A operação `/yokai turn` da skill auxiliar faz esses passos por você. Ela escolhe o agente e o modelo, pergunta só o que o seu pedido deixou em aberto, escreve o prompt, roda o turno e confere o resultado. O `koi setup` instala a skill, como em [Instalar](/docs/koi/install).

Peça no chat, por exemplo: "/yokai turn gere um logo de carpa no opencode". `yokai guidance turn` mostra as regras da skill no terminal.

## De dentro de uma sandbox

O outro agente grava os logs e o login dele na sua pasta de usuário. Se o seu agente roda comandos em uma sandbox, `yokai turn <agente>` e `yokai turn --list <agente>` precisam rodar fora dela. Um `EPERM` em um caminho dentro da sua pasta de usuário é o sinal. `yokai turn --list` sozinho não inicia nenhum agente e roda em qualquer lugar.
