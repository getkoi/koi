# Configurar o agente

Instale o agente que o Yokai vai conduzir, faça login e escolha um modelo. Os passos valem para Claude Code, Codex, Cursor, OpenCode e Google Antigravity.

O Yokai conduz um agente de código pelo Agent Client Protocol (ACP). Os passos são os mesmos para os cinco agentes que o koi testa, e as tabelas mostram o que muda em cada um.

Se você só usa o Junji no chat, pule esta página: qualquer agente que carregue skills serve.

## Escolha o agente

| Agente | Nome no `.koi/yokai.yml` e no `--agent` | Binário ACP no `PATH` |
| --- | --- | --- |
| Claude Code | `claude` (o padrão) | `claude-agent-acp` |
| Codex | `codex` | `codex-acp` |
| Cursor | `cursor` | `cursor-agent` (rodado como `cursor-agent acp`) |
| OpenCode | `opencode` | `opencode` (rodado como `opencode acp`) |
| Google Antigravity | `antigravity` | Nenhum: ele vem só do koi |

O agente do Google é o Antigravity. O Gemini CLI não é um agente do Yokai, embora o `koi setup` instale a skill do Junji nele.

Outros ids do registry ACP também funcionam, por exemplo `--agent goose`, mas o koi não testa esses agentes. Veja [Registry de agentes](/docs/koi/agent-registry).

## 1. Instale

Se o binário ACP do agente já está no seu `PATH`, o Yokai usa esse e você pode pular este passo. Se não está, instale pelo koi:

```bash
koi agents install claude    # ou codex, opencode, antigravity
```

O koi baixa a versão publicada no registry ACP e confere o checksum antes de registrar a instalação.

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

As variáveis de ambiente valem no ambiente que inicia o Yokai. Faça login antes de uma execução sem supervisão, porque uma execução sem credenciais para logo no primeiro turno.

Confirme com um turno real:

```bash
yokai doctor --probe
```

Sem `--probe`, o `yokai doctor` só avisa se a chave de API do Claude Code ou do Codex está definida. No OpenCode ele sempre lembra do login, porque só enxerga os provedores com um turno.

## Login do Antigravity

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

- O Claude Code envia o uso enquanto trabalha, então o medidor atualiza ao vivo. Ele informa o custo, então o `--max-cost` funciona como teto.
- O OpenCode informa o uso no fim de cada turno, e por isso o medidor pode mostrar `usage at turn end` durante o turno. Ele também informa o custo.
- O Cursor não envia uso ao vivo. O cabeçalho do cockpit mostra `waiting` e o medidor mostra a janela declarada do modelo, e os dois são normais.
- O Antigravity informa tokens, mas no nosso teste não informou custo. Use `--max-tokens` como teto.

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

Outros problemas de instalação estão em [Problemas de instalação](/docs/koi/troubleshooting).
