# Cursor

Configure o Cursor como agente do Yokai: instale a CLI do próprio Cursor, faça login, escolha um modelo e saiba o que o Cursor não informa.

| | |
| --- | --- |
| Nome no `.koi/yokai.yml` e no `--agent` | `cursor` |
| Id no registry | `cursor` |
| Binário no `PATH` que o Yokai roda | `cursor-agent` (como `cursor-agent acp`) |
| `koi agents install` | Não: o koi recusa |

## Instalar

Instale você mesmo a CLI do [Cursor](https://cursor.com/docs), de modo que o `cursor-agent` fique no seu `PATH`. O Yokai roda como `cursor-agent acp`.

O `koi agents install cursor` recusa: o Cursor não publica checksum, e o koi nunca instala código que não consegue conferir.

## Fazer login

```bash
cursor-agent login
```

O Yokai reaproveita esse login. O `yokai doctor --probe` envia um turno real para confirmar que ele funciona.

## Escolher um modelo

```yaml
# .koi/yokai.yml
agent: cursor
# Deixe model de fora para usar o padrão do Cursor.
```

Os nomes de exibição e os ids de modelo do Cursor são diferentes, e alguns ids trazem opções entre colchetes. Escolha o modelo no `yokai setup` em vez de digitar um id à mão.

O Cursor não tem seletor de raciocínio. Deixe `effort` de fora num candidato do Cursor: o Yokai ignora o campo e avisa.

## Na sandbox

O Yokai não consegue instalar o Cursor na imagem por você. O Dockerfile que ele propõe interrompe o build de propósito até você colocar o `cursor-agent` na imagem, ou instalar pelo `.koi/sandbox-setup.sh`.

## O que esperar

- O Cursor não envia uso ao vivo. O cockpit mostra `waiting` no cabeçalho e o medidor de contexto mostra a janela declarada do modelo. Os dois são normais.
- Quando o seu plano do Cursor fica sem uso disponível, o Cursor responde o turno com "Upgrade your plan to continue" e informa um turno normal. O Yokai vê um turno que não mudou nada. Confira o seu plano se uma fase parar de avançar.

## Se não funcionar

| O que você vê | O que fazer |
| --- | --- |
| `cursor` is not installed (no `cursor-agent` on PATH) | Instale você mesmo a CLI do Cursor |
| O `koi agents install cursor` recusa: no checksum | Esperado. Instale você mesmo a CLI do Cursor |
| "needs a login" | Rode `cursor-agent login`, depois `yokai doctor --probe` |
| Aviso: `effort … exposes no … selection` | Remova `effort` do candidato do Cursor |
| "Upgrade your plan to continue" no fluxo | O seu plano do Cursor está sem uso disponível |
