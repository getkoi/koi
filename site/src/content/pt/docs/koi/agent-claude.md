# Claude Code

Configure o Claude Code como agente do Yokai: instale o adaptador ACP, faça login, escolha um modelo e prepare a imagem da sandbox.

| | |
| --- | --- |
| Nome no `.koi/yokai.yml` e no `--agent` | `claude` (o agente padrão) |
| Id no registry | `claude-acp` |
| Binário no `PATH` que tem prioridade | `claude-agent-acp` |
| `koi agents install` | Sim |

## Instalar

```bash
koi agents install claude
```

O koi instala o adaptador ACP do Claude a partir do registry, na versão exata publicada, com os scripts de instalação do npm desligados. Se o `claude-agent-acp` já está no seu `PATH`, o Yokai usa esse e você pode pular este passo.

## Fazer login

Use um destes:

- Rode `claude auth login` com a CLI do próprio [Claude Code](https://code.claude.com/docs).
- Defina `ANTHROPIC_API_KEY` no ambiente que inicia o Yokai.

O `yokai doctor` informa quando a chave está definida e avisa quando não está. O `yokai doctor --probe` envia um turno real para confirmar que o login funciona.

## Escolher um modelo

O Claude Code aceita os apelidos `haiku`, `sonnet` e `opus`. Eles seguem as versões que a sua conta oferece.

```yaml
# .koi/yokai.yml
agent: claude
model: sonnet
```

Deixe `model` de fora para usar o padrão do agente. O `yokai setup` lista os ids exatos que o seu adaptador oferece. [Agentes e modelos](/docs/yokai/models) tem um mapeamento completo de tiers.

## Na sandbox

O Dockerfile que o Yokai propõe instala o adaptador com `npm install -g @agentclientprotocol/claude-agent-acp`. A VM precisa das próprias credenciais: veja [Faça login no agente](/docs/yokai/sandbox#faça-login-no-agente).

## O que esperar

- O Claude Code envia o uso enquanto trabalha, então o medidor de contexto do cockpit atualiza ao vivo.
- Ele informa o custo, então o `--max-cost` funciona como teto.

## Se não funcionar

| O que você vê | O que fazer |
| --- | --- |
| `claude` is not installed | Rode `koi agents install claude` |
| "needs a login" | Rode `claude auth login` ou defina `ANTHROPIC_API_KEY`, depois `yokai doctor --probe` |
| Um id de modelo é recusado | Copie o id do seletor no `yokai setup` |
