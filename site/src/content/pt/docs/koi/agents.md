# Agentes

O Yokai conduz um agente de código via ACP. Ele usa o binário do próprio agente que está no seu PATH, ou um que você instalou do registry ACP com o koi agents. Uma execução nunca baixa um agente.

## Onde o Yokai encontra o agente

O Yokai fala com o agente de código pelo Agent Client Protocol (ACP). Para cada nome de agente, ele procura nesta ordem:

1. **O seu `PATH`.** Se o binário ACP do próprio agente estiver lá, ele tem prioridade. Nada que o koi instalou o substitui.
2. **Uma instalação feita com `koi agents install`.** O koi baixa a release do agente do [registry ACP](https://agentclientprotocol.com) público, confere o checksum e registra a instalação.
3. **Nenhum dos dois.** A execução para antes do primeiro turno com "not installed" e o comando que resolve, por exemplo `koi agents install claude`.

Uma execução nunca baixa, instala ou atualiza um agente. Instalar e atualizar são coisas que você faz, com o `koi agents`.

## Os agentes

Cinco agentes são **verificados**: o koi testa esses agentes, e os nomes curtos abaixo funcionam no `.koi/yokai.yml`, no `--agent` e no assistente.

| Nome | Id no registry | Binário no `PATH` que tem prioridade | Login | Configuração |
| --- | --- | --- | --- | --- |
| `claude` | `claude-acp` | `claude-agent-acp` | `claude auth login` ou `ANTHROPIC_API_KEY` | [Claude Code](/docs/koi/agent-claude) |
| `codex` | `codex-acp` | `codex-acp` | `codex login` ou `CODEX_API_KEY` / `OPENAI_API_KEY` | [Codex](/docs/koi/agent-codex) |
| `cursor` | `cursor` | `cursor-agent` (rodado como `cursor-agent acp`) | `cursor-agent login` | [Cursor](/docs/koi/agent-cursor) |
| `opencode` | `opencode` | `opencode` (rodado como `opencode acp`) | `opencode auth login` | [OpenCode](/docs/koi/agent-opencode) |
| `antigravity` | `antigravity-acp` | nenhum: instale com o koi | Um método no arquivo de configuração dele | [Google Antigravity](/docs/koi/agent-antigravity) |

Cada página de configuração cobre instalação, login, escolha de modelo, imagem da sandbox e o que aquele agente informa.

Qualquer outro id do registry também funciona, por exemplo `--agent goose`. O koi marca esse agente como **não verificado**: ele pode funcionar, mas o koi não testa. O `koi agents list` mostra os dois grupos.

O agente do Google é o Antigravity. O Gemini CLI não é um dos agentes do Yokai (o `koi setup` ainda pode instalar a skill do Junji nele).

## Comandos

```bash
koi agents list              # agentes verificados e não verificados, onde cada um resolve, atualizações
koi agents install claude    # instala um ou mais agentes (apelidos ou ids do registry)
koi agents update            # atualiza todos os agentes que o koi instalou; ou indique um
koi agents remove claude     # esquece uma instalação e apaga os arquivos dela
```

O `list` lê o registry de um cache que vale por 6 horas; `--refresh` busca agora. Sem rede, o `list` usa a cópia do cache e avisa. O `install` e o `update` sempre buscam o registry antes.

O `koi doctor` e o `yokai doctor` mostram, para cada agente, onde ele resolve (o seu `PATH` ou a instalação do koi), a versão, se é verificado e se o registry em cache tem uma versão mais nova. Eles nunca usam a rede para isso.

## Checksums

O koi nunca instala código que não consegue conferir:

- Um arquivo binário é conferido contra o sha256 que o registry publica.
- Se o registry não tem sha256 e o arquivo é um asset de release do GitHub, o koi usa o digest sha256 que o GitHub publica para esse asset.
- Se não existe nenhum dos dois, o koi recusa a instalação e diz por quê. O Cursor está nesse caso hoje: instale o `cursor-agent` você mesmo e o Yokai usa o do seu `PATH`.
- Um agente npm é instalado na versão exata do registry, com os scripts de instalação desligados. O koi registra a integridade do pacote a partir do lockfile do npm e recusa se ela não existir.
- Agentes publicados só via `uvx` (Python) são recusados. O koi ainda não consegue conferir esses pacotes.

Os downloads são só HTTPS. O koi descompacta arquivos zip, tar.gz e tar.bz2 e binários simples. Ele nunca roda um instalador (`.dmg`, `.pkg`, `.msi`, `.exe`) nem um script de instalação, e recusa entradas do arquivo que cairiam fora da pasta do agente.

## Onde ficam as instalações

```text
~/.local/share/koi/agents/      # ou $XDG_DATA_HOME/koi/agents, ou $KOI_AGENTS_DIR
  claude-acp/
    installed.json              # id, versão, comando, checksum, data da instalação
    v_0.114.0/                  # a release descompactada
```

Cada instalação é descompactada numa pasta temporária e depois movida para o lugar de uma vez. O `installed.json` é gravado por último. Uma instalação interrompida não deixa versão pela metade.

Enquanto uma execução usa uma versão, o `koi agents update` e o `koi agents remove` mantêm os arquivos dela e avisam. O próximo update ou remove faz a limpeza.

O `KOI_AGENTS_DIR` aponta o koi e o Yokai para outra pasta, por exemplo uma descartável no CI.

## Vindo de versões anteriores

As versões anteriores tinham uma receita fixa por agente. O Claude Code e o Codex recorriam ao `npx -y @agentclientprotocol/<adaptador>` sem versão, então uma execução podia baixar código novo.

- **Nada muda se o adaptador está no seu `PATH`.** O `claude-agent-acp`, o `codex-acp`, o `cursor-agent` e o `opencode` continuam funcionando como antes.
- **Claude Code ou Codex sem o adaptador no `PATH`:** a execução agora para com "not installed". Rode `koi agents install claude` (ou `codex`) uma vez.
- **As suas configurações continuam valendo.** `agent: claude` e os outros nomes no `.koi/yokai.yml` são os mesmos apelidos.
- **As imagens de sandbox** não usam o registry. O Dockerfile que o Yokai gera instala o `claude-agent-acp` e o `codex-acp` com npm, e a sandbox procura o `claude-agent-acp` em vez do `npx`. Uma imagem que você montou antes para o Claude Code precisa de `npm install -g @agentclientprotocol/claude-agent-acp`.
