# Codex

Configure o Codex como agente do Yokai: instale o adaptador ACP, faça login, escolha um modelo e prepare a imagem da sandbox.

| | |
| --- | --- |
| Nome no `.koi/yokai.yml` e no `--agent` | `codex` |
| Id no registry | `codex-acp` |
| Binário no `PATH` que tem prioridade | `codex-acp` |
| `koi agents install` | Sim |

## Instalar

```bash
koi agents install codex
```

O koi instala o adaptador ACP do Codex a partir do registry e confere o pacote antes de registrar a instalação. Se o `codex-acp` já está no seu `PATH`, o Yokai usa esse.

## Fazer login

Use um destes:

- Rode `codex login` com a CLI do próprio [Codex](https://developers.openai.com/codex).
- Defina `CODEX_API_KEY` ou `OPENAI_API_KEY` no ambiente que inicia o Yokai.

O `yokai doctor` informa quando uma chave está definida e avisa quando não há nenhuma. O `yokai doctor --probe` envia um turno real para confirmar que o login funciona.

## Escolher um modelo

```yaml
# .koi/yokai.yml
agent: codex
model: gpt-6-sol
```

Use os ids que o menu do seu Codex oferece: o `yokai setup` lista todos. Deixe `model` de fora para usar o padrão do agente, e deixe `effort` sem valor na primeira execução. [Agentes e modelos](/docs/yokai/models) tem um mapeamento completo de tiers.

## Na sandbox

O Dockerfile que o Yokai propõe instala o adaptador com `npm install -g @agentclientprotocol/codex-acp`. A VM precisa das próprias credenciais: veja [Faça login no agente](/docs/yokai/sandbox#faça-login-no-agente).

## Se não funcionar

| O que você vê | O que fazer |
| --- | --- |
| `codex` is not installed | Rode `koi agents install codex` |
| "needs a login" | Rode `codex login` ou defina `CODEX_API_KEY` / `OPENAI_API_KEY`, depois `yokai doctor --probe` |
| Um id de modelo é recusado | Copie o id do seletor no `yokai setup` |
