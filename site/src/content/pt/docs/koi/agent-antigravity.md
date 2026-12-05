# Google Antigravity

Configure o Google Antigravity como agente do Yokai: instale com o koi, escolha um método de login no arquivo de configuração dele e escolha um modelo.

| | |
| --- | --- |
| Nome no `.koi/yokai.yml` e no `--agent` | `antigravity` |
| Id no registry | `antigravity-acp` |
| Binário no `PATH` que tem prioridade | Nenhum: ele vem só do koi |
| `koi agents install` | Sim |

O agente do Google no Yokai é o Antigravity. O Gemini CLI não é um dos agentes do Yokai.

## Instalar

```bash
koi agents install antigravity
```

O koi baixa a release a partir do registry e confere o checksum. Instalar não faz o login do agente.

## Fazer login

Enquanto você não escolher um método de login, a execução para antes do primeiro turno com "needs a login" e a lista de métodos.

Escolha o método no arquivo de configuração do Antigravity, `~/.gemini/antigravity-acp/settings.json`. Para usar a sua conta Google:

```json
{ "auth": { "type": "oauth-personal" } }
```

| `auth.type` | O que ele usa |
| --- | --- |
| `oauth-personal` | A conta Google logada nesta máquina |
| `gemini-api-key` | A variável de ambiente `GEMINI_API_KEY` |
| `oauth-business` | Uma conta Gemini Enterprise, com projeto e região do Google Cloud |
| `agent-platform` | `GOOGLE_API_KEY`, ou Application Default Credentials com projeto e região |

Depois rode `yokai doctor --probe` para confirmar que o agente responde. O arquivo é do Antigravity: o koi nunca grava nele e nunca faz o login por você.

## Escolher um modelo

```yaml
# .koi/yokai.yml
agent: antigravity
# Deixe model de fora para usar o padrão do Antigravity.
```

Para usar outro modelo, escolha no `yokai setup`, que lista os ids que o Antigravity oferece.

## Na sandbox

O Dockerfile que o Yokai propõe não tem passo de instalação para o Antigravity, e o `yokai doctor` não consegue procurar por ele dentro da VM. Coloque o agente na imagem você mesmo.

## O que esperar

- O Antigravity informa tokens. No nosso teste ele não informou custo: use `--max-tokens` como teto.

## Se não funcionar

| O que você vê | O que fazer |
| --- | --- |
| `antigravity` is not installed | Rode `koi agents install antigravity` |
| "needs a login" e `No authentication method selected` | Crie o arquivo de configuração acima |
| `settings.json status=missing` no log do agente | O arquivo de configuração ainda não existe |
