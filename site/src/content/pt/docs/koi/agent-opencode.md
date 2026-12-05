# OpenCode

Configure o OpenCode como agente do Yokai: instale, conecte um provedor, escolha um modelo com o provedor no id e prepare a imagem da sandbox.

| | |
| --- | --- |
| Nome no `.koi/yokai.yml` e no `--agent` | `opencode` |
| Id no registry | `opencode` |
| Binário no `PATH` que tem prioridade | `opencode` (rodado como `opencode acp`) |
| `koi agents install` | Sim |

## Instalar

```bash
koi agents install opencode
```

O koi baixa a release do OpenCode a partir do registry e confere o checksum. Se o [OpenCode](https://opencode.ai/v2/docs) já está no seu `PATH`, o Yokai usa esse e roda como `opencode acp`.

## Fazer login

O OpenCode precisa de um provedor. Use um destes:

- Rode `opencode auth login`.
- Rode `opencode` e, dentro dele, `/connect`.

O `yokai doctor` sempre lembra desse passo, porque não consegue ver os provedores do OpenCode sem um turno. O `yokai doctor --probe` envia um turno real para confirmar que a conexão funciona.

## Escolher um modelo

O OpenCode usa ids com o provedor: o provedor, uma barra e o modelo.

```yaml
# .koi/yokai.yml
agent: opencode
model: anthropic/claude-sonnet-5-5
```

Os ids dependem dos provedores que você conectou. Escolha um no `yokai setup`, ou rode `/models` dentro do OpenCode no mesmo projeto. Deixe `model` de fora para usar o padrão do OpenCode.

## Na sandbox

O Dockerfile que o Yokai propõe instala o OpenCode com `npm install -g opencode-ai@latest`.

Com o Apple Container, a VM precisa do próprio login: rode `container exec -it yokai-<repo> opencode` e depois `/connect`. Recriar a VM perde esse login. Veja [Faça login no agente](/docs/yokai/sandbox#faça-login-no-agente).

## O que esperar

- O OpenCode informa o uso no fim de cada turno, então o medidor de contexto pode mostrar `usage at turn end` enquanto um turno roda.
- Ele informa o custo, então o `--max-cost` funciona como teto.

## Se não funcionar

| O que você vê | O que fazer |
| --- | --- |
| `opencode` is not installed | Rode `koi agents install opencode` |
| "needs a login" | Rode `opencode auth login`, ou `opencode` e depois `/connect`, depois `yokai doctor --probe` |
| Um id de modelo é recusado | Use o id completo `provedor/modelo` do seletor ou do `/models` |
| O login funciona no host e falha numa VM da Apple | Faça o login dentro da VM, como acima |
