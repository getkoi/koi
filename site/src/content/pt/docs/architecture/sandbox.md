# Modo sandbox

No modo sandbox, o yokai do host inicia uma VM Linux e roda um segundo yokai dentro dela. O agente e os sensores rodam na VM, e o repositório é montado no mesmo caminho.

## Por que uma sandbox

Execuções sem supervisão usam `approve-all` por padrão: o agente pode rodar qualquer comando. Uma sandbox limita o que esse comando alcança e dá a toda execução as mesmas ferramentas, definidas em um arquivo do seu repositório. A próxima pessoa que clonar o repositório consegue montar o mesmo ambiente.

O modo sandbox é opcional. Sem ele, o Yokai roda na sua máquina com o que estiver instalado nela.

## Como as peças se encaixam

Dois processos `yokai` participam. O que você inicia no host é o lançador. O que roda dentro da VM é o supervisor de verdade.

<figure class="diagram" aria-labelledby="dg-sandbox-caption">
<figcaption id="dg-sandbox-caption">O supervisor vai para dentro da VM</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-sandbox-caption">
<svg viewBox="0 0 560 320" width="560" height="320" role="img" aria-labelledby="dg-sandbox-title dg-sandbox-desc">
<title id="dg-sandbox-title">Lançador no host, VM Linux e o repositório compartilhado</title>
<desc id="dg-sandbox-desc">O yokai no host lê as configurações do repositório e inicia o yokai interno numa VM Linux gerida pelo sbx ou pelo container. Dentro da VM, o yokai interno fala com o agente de código por ACP e roda os sensores. O agente edita arquivos e os sensores leem a árvore do repositório, montado na VM no mesmo caminho do host.</desc>
<defs><marker id="dg-sandbox-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="56" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="80">yokai no host</text>
<path class="dg-line" d="M164 80H212" marker-end="url(#dg-sandbox-head)"/>
<text class="dg-note" x="188" y="64">exec</text>
<rect class="dg-box is-group" x="200" y="8" width="360" height="232" rx="4"/>
<text class="dg-note is-start" x="224" y="32">VM Linux · sbx ou container</text>
<rect class="dg-box" x="216" y="56" width="144" height="48" rx="4"/>
<text class="dg-label" x="288" y="80">yokai interno</text>
<path class="dg-line" d="M364 80H388" marker-start="url(#dg-sandbox-head)" marker-end="url(#dg-sandbox-head)"/>
<rect class="dg-box" x="392" y="56" width="160" height="48" rx="4"/>
<text class="dg-label" x="472" y="80">Agente de código</text>
<path class="dg-line" d="M288 108V148" marker-end="url(#dg-sandbox-head)"/>
<rect class="dg-box" x="216" y="152" width="144" height="48" rx="4"/>
<text class="dg-label" x="288" y="176">Sensores</text>
<path class="dg-line" d="M80 108V260" marker-end="url(#dg-sandbox-head)"/>
<text class="dg-note is-start" x="96" y="184">lê configurações</text>
<path class="dg-line" d="M472 108V260" marker-end="url(#dg-sandbox-head)"/>
<text class="dg-note is-end" x="456" y="184">edita</text>
<path class="dg-line" d="M288 204V260" marker-end="url(#dg-sandbox-head)"/>
<rect class="dg-box is-solid" x="0" y="264" width="560" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="288">Repositório, montado no mesmo caminho</text>
</svg>
</div>
</figure>

Quando `sandbox.enabled` é true e você não passou `--host`, o lançador:

1. Cria a sandbox nomeada a partir da sua imagem, se ela não existir. O nome padrão é `yokai-<pasta do repositório>`.
2. Copia para a VM um build Linux do `yokai`: `/home/agent/.local/bin/yokai` no Docker Sandboxes, `/usr/local/bin/yokai` no Apple Container.
3. Roda `.koi/sandbox-setup.sh` uma vez, se existir, e registra que rodou.
4. Inicia o `yokai` interno com `YOKAI_SANDBOX_INNER=1`, repassando as suas flags. Essa variável impede que o processo interno abra outra sandbox ou o setup.

O repositório é montado com leitura e escrita no mesmo caminho absoluto do host. As mudanças que o agente faz dentro da VM caem direto no seu checkout. A VM tem acesso à rede.

## Backends

| Backend | Configuração | Ferramenta no host | Observações |
| --- | --- | --- | --- |
| Docker Sandboxes | `backend: docker` (padrão) | `sbx`, com o Docker Desktop rodando | As credenciais podem vir do host por `sbx secret` |
| Apple Container | `backend: apple` | `container`, macOS 26 em Apple silicon | Usa 8 GB de memória e 4 CPUs por padrão; você faz login no agente dentro da VM |

## A imagem

A imagem é construída a partir de `.koi/Dockerfile.sandbox`, um arquivo do seu repositório. Ela precisa instalar o agente de código configurado e todas as ferramentas que os sensores chamam. O Yokai não instala agentes para você. O setup pode propor um Dockerfile. Approve and build salva o arquivo, faz o build da imagem e substitui a sandbox nomeada.

```yaml
# .koi/yokai.yml
sandbox:
  enabled: true
  backend: docker
  image: daylist-sandbox
```

`.koi/sandbox-setup.sh` é uma saída de emergência para a preparação que a imagem não consegue fazer. Prefira o Dockerfile.

## Binários Linux

A VM precisa de um `yokai` para Linux da mesma versão do binário do host. O lançador procura um nesta ordem:

1. O caminho em `YOKAI_LINUX_BINARY`, se definido.
2. Uma cópia guardada desta versão em `${KOI_DATA_DIR:-~/.local/share/koi}/bin/yokai-linux-<arch>-v<version>`.
3. Um download de `yokai-<arch>-unknown-linux-musl.tar.xz` da release `v<version>` no GitHub, conferido com o `.sha256` e depois guardado.
4. Um build local antigo em `${KOI_DATA_DIR:-~/.local/share/koi}/bin/yokai-linux-<arch>`, só se o download falhar.

`<arch>` é a arquitetura do host, `aarch64` ou `x86_64`, porque a VM roda a mesma do host. Fixar a versão mantém o supervisor dentro da VM idêntico ao do host. `yokai doctor` mostra qual cópia a próxima execução vai usar. [Sandboxes](/docs/yokai/sandbox#binários-linux) cobre o caso de um build de desenvolvimento.

## Revisão do gate e o ambiente

Os sensores são revisados no ambiente em que vão rodar. A impressão digital da revisão em `.koi/yokai.yml` cobre o backend, a imagem, o Dockerfile e o hook de preparação. Trocar do host para a sandbox, ou refazer o build da imagem, pede um novo teste de fumaça dos mesmos scripts antes de o Yokai executar uma fase.

## O que pode dar errado

- `opencode not found` dentro da VM. A imagem não instala o agente. Acrescente-o ao Dockerfile, refaça o build e recrie a sandbox.
- A imagem mudou, mas as ferramentas não. Uma sandbox existente mantém o sistema de arquivos antigo. Recrie-a pelo setup, ou remova-a com `sbx rm` (Docker) ou `container stop` e `container rm` (Apple).
- `no release asset at …` ou `could not download …`. O lançador não conseguiu baixar o `yokai` para Linux. Confira a rede, ou defina `YOKAI_LINUX_BINARY` com um build Linux.
- O login funciona no host e falha na VM. No Apple Container, faça login dentro da VM, por exemplo `container exec -it yokai-daylist opencode` e depois `/connect`.

Para rodar uma execução no host mesmo assim, use `yokai --host`. [Sandboxes](/docs/yokai/sandbox) é o passo a passo.
