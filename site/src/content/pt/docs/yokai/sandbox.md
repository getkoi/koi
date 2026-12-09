# Sandboxes

Rode o agente e as suas verificações em uma VM Linux montada a partir de um Dockerfile do seu repositório. Passo a passo para Docker Sandboxes e Apple Container.

A sandbox é opcional. Ela roda o agente e as suas verificações em uma VM Linux, então toda execução usa as mesmas ferramentas e os comandos do agente ficam dentro da VM. [Modo sandbox](/docs/architecture/sandbox) explica como as peças se ligam, e esta página é o passo a passo.

Duas palavras para não confundir: a imagem guarda o seu agente e as suas ferramentas de teste, e a sandbox é a VM nomeada que o Yokai cria a partir dessa imagem e reaproveita entre as execuções.

## Prepare a imagem

1. **Escolha um backend.**

   | Backend | Do que você precisa |
   | --- | --- |
   | Docker Sandboxes | Docker Desktop aberto e a CLI `sbx` instalada. Rode `sbx login` uma vez |
   | Apple Container | macOS 26 com Apple Silicon. Inicie o serviço com `container system start` |

2. **Abra o setup** na raiz do repositório com `yokai setup`. Em Configuration, defina Environment (`e`) como o backend e dê uma tag à imagem (`i`).
3. **Leia o Dockerfile.** Na etapa Environment, o Yokai propõe `.koi/Dockerfile.sandbox` se ele não existir. Ele precisa instalar cada agente configurado e toda ferramenta que os seus [sensores](/docs/yokai/sensors) chamam.
4. **Escolha Approve and build.** O Yokai salva o arquivo, monta a imagem e substitui a sandbox nomeada.

O usuário final da imagem precisa conseguir gravar onde o lançador copia o `yokai`. Os modelos para Docker usam o usuário `agent` e `/home/agent/.local/bin`. As imagens para Apple normalmente continuam como `root` e usam `/usr/local/bin`.

O setup salva a escolha:

```yaml
# .koi/yokai.yml
sandbox:
  enabled: true
  backend: docker      # ou apple
  image: daylist-sandbox
  # name: yokai-daylist   padrão: yokai-<pasta do repositório>
  # memory: 8g            só Apple; padrão de 8 GB
  # cpus: 4               só Apple; padrão de 4
```

## Receitas prontas

As [receitas de sandbox](/receitas/sandbox) trazem o `yokai.yml` e o Dockerfile de 12 combinações de stack, backend e agente. Esta é a de Node no Docker Sandboxes com o Claude Code. Ela parte do modelo do Docker, instala o Node e o agente e termina no usuário `agent`:

```dockerfile
# .koi/Dockerfile.sandbox
FROM docker/sandbox-templates:shell-docker

USER root
RUN apt-get update -qq \
 && apt-get install -y -qq curl ca-certificates git nodejs npm \
 && rm -rf /var/lib/apt/lists/*

RUN npm install -g @anthropic-ai/claude-code && command -v claude

USER agent
WORKDIR /home/agent
```

| O seu projeto | Receita |
| --- | --- |
| Node, Docker Sandboxes, Claude Code | [Sandbox node · docker · claude](/receitas/sandbox#sandbox-node-docker-claude) |
| Rust, Apple Container, OpenCode | [Sandbox rust · apple · opencode](/receitas/sandbox#sandbox-rust-apple-opencode) |

## Inicie a sandbox

Rode uma fase:

```bash
yokai setup --once
```

Revise os sensores neste ambiente e escolha Start run. O Yokai cria ou reaproveita a sandbox nomeada e inicia o supervisor dentro dela. As mudanças caem no seu próprio checkout, porque o repositório é montado no mesmo caminho.

Para montar a imagem manualmente em vez de pelo setup, use a mesma tag de `sandbox.image`:

```bash
# Docker Sandboxes
docker build -f .koi/Dockerfile.sandbox -t daylist-sandbox .

# Apple Container
container build -f .koi/Dockerfile.sandbox -t daylist-sandbox .
```

## Faça login no agente

| Backend | Como o agente recebe o login |
| --- | --- |
| Docker Sandboxes | As credenciais do host passam pelo `sbx secret` ou pelo proxy dele |
| Apple Container | Faça login dentro da VM. No OpenCode: `container exec -it yokai-daylist opencode` e depois `/connect`. Recriar a VM perde esse login |

O `yokai doctor --probe` confere os agentes configurados, mas a checagem de login ao vivo roda no host. Uma checagem que passa não prova que a VM está com login.

## Atualize a sandbox

Montar uma tag de novo não muda uma VM que já existe. Recrie a sandbox depois de mudar a imagem, o agente, as ferramentas de teste ou o tamanho da VM Apple.

| Como | Comando |
| --- | --- |
| Pelo setup | Approve and build |
| Docker, manualmente | `sbx rm yokai-daylist` |
| Apple, manualmente | `container stop yokai-daylist` e depois `container rm yokai-daylist` |

Depois rode de novo, faça login de novo se precisar e repita o teste dos sensores no setup.

Use o `.koi/sandbox-setup.sh` só para uma preparação única que a imagem não consegue fazer. O lançador registra que ele rodou em `/home/agent/.local/share/koi/` (Docker) ou `/var/lib/koi/` (Apple). Agentes e ferramentas de teste ficam no Dockerfile.

## Rode no host

Para uma execução na sua própria máquina:

```bash
yokai --host --once
```

A execução seguinte volta a usar a sandbox. Defina `sandbox.enabled: false` para o host ser o padrão. Nos dois casos, os sensores precisam de um teste no ambiente em que rodam.

## Binários Linux

O lançador copia para a VM um `yokai` Linux da mesma versão do binário do host, então você não precisa baixá-lo. Ele procura nesta ordem:

1. **`YOKAI_LINUX_BINARY`**, um caminho explícito. Vence todo o resto. Use para builds de desenvolvimento ou um espelho offline.
2. **Uma cópia em cache desta versão**, em `${KOI_DATA_DIR:-~/.local/share/koi}/bin/yokai-linux-<arch>-v<version>`.
3. **Um download** de `yokai-<arch>-unknown-linux-musl.tar.xz` em `https://github.com/getkoi/koi/releases/download/v<version>/`. O lançador confere o arquivo com o `.sha256` publicado, recusa uma diferença e guarda em cache com o nome acima.
4. **Um build local mais antigo** em `${KOI_DATA_DIR:-~/.local/share/koi}/bin/yokai-linux-<arch>`, usado só quando o download falha.

`<arch>` é a arquitetura do host: `aarch64` em Apple Silicon, `x86_64` em Intel. Por isso a primeira execução em sandbox de uma versão precisa de acesso de rede ao GitHub. O `yokai doctor` mostra qual cópia a próxima execução vai usar, sem tocar na rede.

Se nada funcionar, por exemplo em um build de desenvolvimento não publicado e sem rede, monte o arquivo uma vez a partir de um clone do koi com `scripts/build-linux-artifacts.sh`, ou aponte `YOKAI_LINUX_BINARY` para um `yokai` Linux.

## O que pode dar errado

| Sintoma | Correção |
| --- | --- |
| `failed to connect to the docker API` | Abra o Docker Desktop |
| `sbx` ou `container` não encontrado | Instale a CLI do backend, ou use `--host` |
| Agente não encontrado dentro da VM | Instale no Dockerfile, monte a imagem e recrie a sandbox |
| As ferramentas não mudaram depois de editar o Dockerfile | Recrie a sandbox |
| `no release asset at …` ou `could not download …` | Confira a rede, ou defina `YOKAI_LINUX_BINARY` |

[Problemas na execução](/docs/yokai/troubleshooting#sandbox) tem a lista completa.
