# Sandboxes

Rode o agente e as verificações em uma VM Linux criada a partir de um Dockerfile do seu repositório. Passo a passo para Docker Sandboxes e Apple Container.

A imagem guarda o agente e as ferramentas de teste. A sandbox é a VM nomeada que o Yokai cria a partir dessa imagem e reaproveita entre as execuções. As duas são definidas por arquivos do repositório, então qualquer pessoa consegue montar o mesmo ambiente. [Modo sandbox](/docs/architecture/sandbox) explica como as peças se ligam.

## Prepare a imagem

Escolha um backend:

- Docker Sandboxes: Docker Desktop rodando e a CLI `sbx` instalada. Rode `sbx login` uma vez.
- Apple Container: macOS 26 em Apple silicon. Inicie o serviço com `container system start`.

Abra o setup na raiz do repositório:

```bash
yokai setup
```

Em Configuration, ponha Environment (`e`) no backend e dê uma tag à imagem (`i`). Na etapa Environment, o Yokai propõe `.koi/Dockerfile.sandbox` se ele não existir. Leia o arquivo. Ele precisa instalar cada agente configurado e todas as ferramentas que os seus [sensores](/docs/yokai/sensors) chamam. Depois escolha Approve and build: o Yokai salva o arquivo, faz o build da imagem e substitui a sandbox nomeada.

O usuário final da imagem precisa conseguir gravar onde o lançador copia o `yokai`. Os templates Docker usam o usuário `agent` e `/home/agent/.local/bin`. As imagens Apple em geral ficam como `root` e usam `/usr/local/bin`.

O setup salva a escolha:

```yaml
# .koi/yokai.yml
sandbox:
  enabled: true
  backend: docker      # ou apple
  image: daylist-sandbox
  # name: yokai-daylist   padrão: yokai-<pasta do repositório>
  # memory: 8g            só Apple; padrão 8 GB
  # cpus: 4               só Apple; padrão 4
```

As [receitas de sandbox](/receitas#sandboxes) têm Dockerfiles de exemplo.

## Binários Linux

O lançador copia para a VM um `yokai` para Linux da mesma versão do binário do host. Você não precisa baixá-lo. Ele procura nesta ordem:

1. `YOKAI_LINUX_BINARY`, um caminho explícito. Ele tem prioridade sobre todo o resto. Use para builds de desenvolvimento ou um espelho offline.
2. Uma cópia guardada desta versão: `${KOI_DATA_DIR:-~/.local/share/koi}/bin/yokai-linux-<arch>-v<version>`.
3. Um download de `yokai-<arch>-unknown-linux-musl.tar.xz` em `https://github.com/getkoi/koi/releases/download/v<version>/`. O lançador confere o arquivo com o `.sha256` publicado, recusa se não bater e guarda a cópia com o nome acima.
4. Um build local antigo em `${KOI_DATA_DIR:-~/.local/share/koi}/bin/yokai-linux-<arch>`, usado só quando o download falha.

`<arch>` é a arquitetura do host: `aarch64` em Apple silicon, `x86_64` em Intel. Por isso, a primeira execução em sandbox de uma release precisa de acesso ao GitHub. `yokai doctor` mostra qual cópia a próxima execução vai usar, sem acessar a rede.

Se nada funcionar, por exemplo em um build de desenvolvimento sem release e sem rede, gere o arquivo uma vez a partir de um clone do koi com `scripts/build-linux-artifacts.sh`, ou aponte `YOKAI_LINUX_BINARY` para um `yokai` para Linux. `yokai --host` roda sem a sandbox.

## Inicie a sandbox

Para fazer o build da imagem manualmente, sem o setup:

```bash
# Docker Sandboxes
docker build -f .koi/Dockerfile.sandbox -t daylist-sandbox .

# Apple Container
container build -f .koi/Dockerfile.sandbox -t daylist-sandbox .
```

Use a mesma tag de `sandbox.image`. Depois execute uma fase:

```bash
yokai setup --once
```

Revise os sensores neste ambiente e escolha Start run. O Yokai cria ou reaproveita a sandbox nomeada, copia o binário Linux para dentro, roda `.koi/sandbox-setup.sh` uma vez, se existir, e inicia o supervisor lá dentro. O repositório é montado com leitura e escrita no mesmo caminho do host, então as mudanças caem no seu checkout. A VM tem acesso à rede.

## Faça login no agente

- O Docker Sandboxes pode repassar as credenciais do host por `sbx secret` ou pelo proxy dele.
- O Apple Container precisa de login dentro da VM. No OpenCode: `container exec -it yokai-daylist opencode` e depois `/connect`. Recriar a VM perde esse login.

`yokai doctor --probe` confere os agentes configurados. A checagem de login ao vivo roda no host, então um sucesso no host não prova que a VM está logada.

## Atualize a sandbox

Recrie a sandbox depois de mudar a imagem, o agente, as ferramentas de teste ou o tamanho da VM Apple. Refazer o build de uma tag não muda uma VM que já existe. O Approve and build do setup faz a substituição. Manualmente: `sbx rm yokai-daylist` no Docker, `container stop yokai-daylist` e `container rm yokai-daylist` no Apple. Depois inicie de novo, faça login de novo se precisar e repita a revisão de fumaça dos sensores.

Use `.koi/sandbox-setup.sh` para uma preparação única que a imagem não consegue fazer. O lançador registra que ele rodou em `/home/agent/.local/share/koi/` (Docker) ou em `/var/lib/koi/` (Apple). Deixe agentes e ferramentas de teste no Dockerfile.

## Rode no host

Para uma execução na sua própria máquina:

```bash
yokai --host --once
```

A execução seguinte volta a usar a sandbox. Defina `sandbox.enabled: false` para tornar o host o padrão. Nos dois casos, os sensores precisam de uma revisão de fumaça no ambiente em que vão rodar.

## O que pode dar errado

| Sintoma | Correção |
| --- | --- |
| `failed to connect to the docker API` | Abra o Docker Desktop |
| `sbx` ou `container` não encontrado | Instale a CLI do backend, ou use `--host` |
| Agente não encontrado dentro da VM | Instale-o no Dockerfile, refaça o build e recrie a sandbox |
| `chmod … /usr/local/bin/yokai: Operation not permitted` (Apple) | Termine o Dockerfile como `root`, refaça o build e recrie |
| `no release asset at …` ou `could not download …` | Confira a rede, ou defina `YOKAI_LINUX_BINARY`. Veja [Binários Linux](#binários-linux) |
| Ferramentas iguais depois de editar o Dockerfile | Recrie a sandbox |
| Falta de memória no Apple | Aumente `memory` e `cpus` e recrie. Os limites são fixados na criação |

Mais em [Diagnóstico da execução](/docs/yokai/troubleshooting#sandbox).
