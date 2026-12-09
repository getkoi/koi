# Configurar o agente

Instale o agente que o Yokai conduz, faça login e escolha um modelo. A página cobre Claude Code, Codex, Cursor, OpenCode e Google Antigravity, e mostra de onde o koi instala cada um.

O Yokai conduz um agente de código pelo Agent Client Protocol (ACP). Os passos são os mesmos para os cinco agentes que o koi testa, e as tabelas mostram o que muda em cada um.

Se você só usa o Junji no chat, pule esta página: qualquer agente que carregue skills serve.

## Os agentes testados

| Agente | Nome no `.koi/yokai.yml` e no `--agent` | Binário ACP no `PATH` | Id no registry |
| --- | --- | --- | --- |
| Claude Code | `claude` (o padrão) | `claude-agent-acp` | `claude-acp` |
| Codex | `codex` | `codex-acp` | `codex-acp` |
| Cursor | `cursor` | `cursor-agent` (rodado como `cursor-agent acp`) | `cursor` |
| OpenCode | `opencode` | `opencode` (rodado como `opencode acp`) | `opencode` |
| Google Antigravity | `antigravity` | Nenhum: ele vem só do koi | `antigravity-acp` |

O agente do Google é o Antigravity. O Gemini CLI não é um agente do Yokai, embora o `koi setup` instale a skill do Junji nele.

Qualquer outro id do [registry ACP](https://agentclientprotocol.com) também funciona, por exemplo `--agent goose`. O koi marca esse agente como **não verificado**: ele pode funcionar, mas o koi não testa.

## Onde o Yokai encontra o agente

Para cada nome de agente, o Yokai procura primeiro no seu `PATH` e depois nas instalações do koi. O binário do `PATH` tem prioridade, e nada que o koi instalou o substitui.

<figure class="diagram" aria-labelledby="dg-find-caption">
<figcaption id="dg-find-caption">Primeiro o PATH, depois o koi</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-find-caption">
<svg viewBox="0 0 560 296" width="560" height="296" role="img" aria-labelledby="dg-find-title dg-find-desc">
<title id="dg-find-title">A ordem em que o Yokai procura o agente</title>
<desc id="dg-find-desc">A partir do nome do agente, o Yokai procura o binário ACP no seu PATH. Se achou, inicia o agente. Se não achou, procura uma instalação feita com koi agents install e, se achou, inicia o agente. Sem nenhum dos dois, a execução para antes do primeiro turno com a mensagem not installed.</desc>
<defs><marker id="dg-find-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="48">Nome do agente</text>
<path class="dg-line" d="M164 48H196" marker-end="url(#dg-find-head)"/>
<rect class="dg-box" x="200" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="48">Seu PATH</text>
<path class="dg-line" d="M364 48H396" marker-end="url(#dg-find-head)"/>
<text class="dg-note" x="380" y="8">achou</text>
<rect class="dg-box is-solid" x="400" y="24" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="480" y="48">Inicia o agente</text>
<path class="dg-line" d="M280 76V132" marker-end="url(#dg-find-head)"/>
<text class="dg-note is-end" x="264" y="104">não achou</text>
<rect class="dg-box" x="200" y="136" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="160">Instalação do koi</text>
<path class="dg-line" d="M364 160H480V76" marker-end="url(#dg-find-head)"/>
<text class="dg-note" x="420" y="144">achou</text>
<path class="dg-line" d="M280 188V228" marker-end="url(#dg-find-head)"/>
<text class="dg-note is-end" x="264" y="208">não achou</text>
<rect class="dg-box" x="200" y="232" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="256">Execução para</text>
<text class="dg-note is-start" x="376" y="256">not installed</text>
</svg>
</div>
</figure>

Sem nenhum dos dois, a execução para antes do primeiro turno com "not installed" e o comando que resolve, por exemplo `koi agents install claude`. Uma execução nunca baixa, instala ou atualiza um agente: isso é você quem faz, com o `koi agents`.

## 1. Instale

Se o binário ACP do agente já está no seu `PATH`, pule este passo. Se não está, instale pelo koi:

```bash
koi agents install claude    # ou codex, opencode, antigravity
```

O koi baixa a versão publicada no registry ACP e [confere o checksum](#como-o-koi-confere-o-que-instala) antes de registrar a instalação.

O Cursor é a exceção. Ele não publica checksum, então o `koi agents install cursor` recusa. Instale você mesmo a CLI do [Cursor](https://cursor.com/docs), de modo que o `cursor-agent` fique no `PATH`.

## 2. Faça login

O Yokai não tem login próprio: ele reaproveita o do agente.

| Agente | Como fazer login |
| --- | --- |
| Claude Code | `claude auth login`, `claude setup-token` ou a variável `ANTHROPIC_API_KEY` |
| Codex | `codex login`, ou `CODEX_API_KEY` / `OPENAI_API_KEY` |
| Cursor | `cursor-agent login` |
| OpenCode | `opencode auth login`, ou `/connect` dentro do `opencode` |
| Google Antigravity | Um método no arquivo de configuração dele, [descrito abaixo](#login-do-antigravity) |

As variáveis de ambiente valem no ambiente que inicia o Yokai. Faça login antes de uma execução sem ninguém olhando, porque uma execução sem credenciais para logo no primeiro turno.

Confirme com um turno real:

```bash
yokai doctor --probe
```

Sem `--probe`, o `yokai doctor` só avisa se a chave de API do Claude Code ou do Codex está definida. No OpenCode ele sempre lembra do login, porque só enxerga os provedores com um turno.

### Login do Antigravity

O Antigravity lê o método de login em `~/.gemini/antigravity-acp/settings.json`. Enquanto você não escolhe um, a execução para antes do primeiro turno com "needs a login" e a lista de métodos.

Para usar a sua conta Google:

```json
{ "auth": { "type": "oauth-personal" } }
```

| `auth.type` | O que ele usa |
| --- | --- |
| `oauth-personal` | A conta Google logada nesta máquina |
| `gemini-api-key` | A variável de ambiente `GEMINI_API_KEY` |
| `oauth-business` | Uma conta Gemini Enterprise, com projeto e região do Google Cloud |
| `agent-platform` | `GOOGLE_API_KEY`, ou Application Default Credentials com projeto e região |

O arquivo é do Antigravity: o koi nunca grava nele e nunca faz o login por você.

## 3. Escolha um modelo

```yaml
# .koi/yokai.yml
agent: claude
model: sonnet
```

Deixe `model` de fora para usar o padrão do agente. Para trocar, prefira o seletor do `yokai setup`, que lista os ids exatos que o agente oferece.

| Agente | Como são os ids | Exemplo |
| --- | --- | --- |
| Claude Code | Os apelidos `haiku`, `sonnet` e `opus`, que seguem as versões da sua conta | `sonnet` |
| Codex | Os ids do menu do Codex | `gpt-6-sol` |
| Cursor | Ids diferentes dos nomes de exibição, alguns com opções entre colchetes | Escolha no `yokai setup` |
| OpenCode | `provedor/modelo`, conforme os provedores conectados. O `/models` lista todos | `anthropic/claude-sonnet-5-5` |
| Google Antigravity | Os ids que o Antigravity oferece | Escolha no `yokai setup` |

No Codex, deixe `effort` sem valor na primeira execução. No Cursor, deixe sempre: ele não tem seletor de raciocínio, então o Yokai ignora o campo e avisa.

[Agentes e modelos](/docs/yokai/models) traz um mapeamento completo de tiers.

## 4. Prepare a sandbox

Este passo só vale para quem roda em sandbox. O Dockerfile que o Yokai propõe instala o agente quando consegue:

| Agente | Na imagem |
| --- | --- |
| Claude Code | `npm install -g @agentclientprotocol/claude-agent-acp` |
| Codex | `npm install -g @agentclientprotocol/codex-acp` |
| OpenCode | `npm install -g opencode-ai@latest` |
| Cursor | O build para de propósito até você pôr o `cursor-agent` na imagem, ou instalá-lo pelo `.koi/sandbox-setup.sh` |
| Google Antigravity | Não há passo de instalação, e o `yokai doctor` não o procura dentro da VM. Coloque o agente na imagem você mesmo |

A VM precisa das próprias credenciais. No Codex, prefira uma chave de API e `NO_BROWSER=1`. No OpenCode com Apple Container, rode `container exec -it yokai-<repo> opencode` e depois `/connect`: recriar a VM perde esse login.

Veja [Faça login no agente](/docs/yokai/sandbox#faça-login-no-agente).

## O que cada agente informa

O medidor de contexto do cockpit e os tetos de gasto dependem do que o agente informa:

| Agente | Uso de contexto | Teto de gasto |
| --- | --- | --- |
| Claude Code | Ao vivo, enquanto trabalha | Informa custo: use `--max-cost` |
| OpenCode | No fim de cada turno. Durante o turno, o medidor pode mostrar `usage at turn end` | Informa custo: use `--max-cost` |
| Cursor | Nenhum ao vivo. O cabeçalho mostra `waiting` e o medidor, a janela declarada do modelo. Os dois são normais | |
| Google Antigravity | Informa tokens | No nosso teste não informou custo: use `--max-tokens` |

## Comandos do koi agents

| Comando | O que faz |
| --- | --- |
| `koi agents list` | Lista os agentes verificados e não verificados, onde cada um resolve e se há atualização |
| `koi agents install claude` | Instala um ou mais agentes, pelo apelido ou pelo id do registry |
| `koi agents update` | Atualiza todos os agentes que o koi instalou, ou só o que você indicar |
| `koi agents remove claude` | Esquece uma instalação e apaga os arquivos dela |

O `list` lê o registry de um cache que vale por 6 horas, e `--refresh` busca agora. Sem rede, ele usa a cópia do cache e avisa. Já o `install` e o `update` sempre buscam o registry antes.

O `koi doctor` e o `yokai doctor` mostram onde cada agente resolve: o seu `PATH` ou a instalação do koi. Mostram também a versão, se o agente é verificado e se o registry em cache tem uma versão mais nova. Eles nunca usam a rede para isso.

## Como o koi confere o que instala

O koi nunca instala código que não consegue conferir. Sem um checksum para comparar, ele recusa a instalação e diz por quê.

<figure class="diagram" aria-labelledby="dg-install-caption">
<figcaption id="dg-install-caption">Sem checksum, sem instalação</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-install-caption">
<svg viewBox="0 0 560 200" width="560" height="200" role="img" aria-labelledby="dg-install-title dg-install-desc">
<title id="dg-install-title">O caminho de uma instalação com koi agents install</title>
<desc id="dg-install-desc">O koi lê a versão no registry ACP, baixa a release por HTTPS e confere o checksum. Se o checksum confere, ele instala o agente. Se não existe checksum, ele recusa a instalação.</desc>
<defs><marker id="dg-install-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="48">Registry ACP</text>
<path class="dg-line" d="M164 48H196" marker-end="url(#dg-install-head)"/>
<rect class="dg-box" x="200" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="48">Baixa a release</text>
<text class="dg-note" x="280" y="8">só HTTPS</text>
<path class="dg-line" d="M364 48H396" marker-end="url(#dg-install-head)"/>
<rect class="dg-box is-solid" x="400" y="24" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="480" y="48">Confere o checksum</text>
<path class="dg-line" d="M520 76V132" marker-end="url(#dg-install-head)"/>
<text class="dg-note is-end" x="504" y="112">confere</text>
<path class="dg-line" d="M440 76V96H280V132" marker-end="url(#dg-install-head)"/>
<text class="dg-note is-end" x="264" y="112">sem checksum</text>
<rect class="dg-box" x="200" y="136" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="160">Recusa</text>
<rect class="dg-box" x="400" y="136" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="160">Instala</text>
</svg>
</div>
</figure>

| O que o agente publica | Como o koi confere |
| --- | --- |
| Um arquivo binário com sha256 no registry | Compara o arquivo com esse sha256 |
| Um asset de release do GitHub, sem sha256 no registry | Usa o digest sha256 que o GitHub publica para o asset |
| Um pacote npm | Instala a versão exata do registry, com os scripts de instalação desligados. Registra a integridade do pacote a partir do lockfile do npm e recusa se ela não existir |
| Nenhum checksum | Recusa. O Cursor está nesse caso hoje: instale o `cursor-agent` você mesmo e o Yokai usa o do seu `PATH` |
| Só `uvx` (Python) | Recusa. O koi ainda não consegue conferir esses pacotes |

Os downloads são só HTTPS. O koi descompacta arquivos zip, tar.gz e tar.bz2 e binários simples.

Ele nunca roda um instalador (`.dmg`, `.pkg`, `.msi`, `.exe`) nem um script de instalação. Também recusa entradas do arquivo que cairiam fora da pasta do agente.

## Onde ficam as instalações

```text
~/.local/share/koi/agents/      # ou $XDG_DATA_HOME/koi/agents, ou $KOI_AGENTS_DIR
  claude-acp/
    installed.json              # id, versão, comando, checksum, data da instalação
    v_0.114.0/                  # a release descompactada
```

Cada instalação é descompactada numa pasta temporária e depois movida para o lugar de uma vez, e o `installed.json` é gravado por último. Por isso, uma instalação interrompida não deixa versão pela metade.

Enquanto uma execução usa uma versão, o `koi agents update` e o `koi agents remove` mantêm os arquivos dela e avisam. O próximo update ou remove faz a limpeza.

O `KOI_AGENTS_DIR` aponta o koi e o Yokai para outra pasta, por exemplo uma descartável no CI.

## Vindo de versões anteriores

As versões anteriores tinham uma receita fixa por agente. O Claude Code e o Codex recorriam ao `npx -y @agentclientprotocol/<adaptador>` sem versão, então uma execução podia baixar código novo.

| Sua situação | O que muda |
| --- | --- |
| O adaptador está no seu `PATH` | Nada. O `claude-agent-acp`, o `codex-acp`, o `cursor-agent` e o `opencode` continuam funcionando como antes |
| Claude Code ou Codex sem o adaptador no `PATH` | A execução agora para com "not installed". Rode `koi agents install claude` (ou `codex`) uma vez |
| Configurações no `.koi/yokai.yml` | Continuam valendo. `agent: claude` e os outros nomes são os mesmos apelidos |
| Imagens de sandbox | Não usam o registry. O Dockerfile que o Yokai gera instala o `claude-agent-acp` e o `codex-acp` com npm, e a sandbox procura o `claude-agent-acp` em vez do `npx`. Uma imagem que você montou antes para o Claude Code precisa de `npm install -g @agentclientprotocol/claude-agent-acp` |

## Se não funcionar

| O que você vê | O que fazer |
| --- | --- |
| `` `claude` is not installed `` (ou outro agente) | Rode `koi agents install` com o nome do agente. No Cursor, instale a CLI você mesmo |
| O `koi agents install cursor` recusa: no checksum | É o esperado. Instale a CLI do Cursor você mesmo |
| "needs a login" | Faça o login do passo 2 e rode `yokai doctor --probe` |
| "needs a login" com `No authentication method selected`, ou `settings.json status=missing` no log | O arquivo de configuração do Antigravity ainda não existe. Crie-o como em [Login do Antigravity](#login-do-antigravity) |
| Um id de modelo é recusado | Copie o id do seletor do `yokai setup`. No OpenCode, use o id completo `provedor/modelo` |
| Aviso: `effort … exposes no … selection` | Remova `effort` do candidato do Cursor |
| "Upgrade your plan to continue" no fluxo, e a fase não avança | O seu plano do Cursor está sem uso disponível. O Cursor informa um turno normal, então o Yokai vê um turno que não mudou nada |
| O login funciona no host e falha numa VM da Apple | Faça o login dentro da VM, como no passo 4 |

Outros problemas de instalação estão em [Instalar](/docs/koi/install#o-que-pode-dar-errado).
