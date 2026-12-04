# Depurar um adaptador de agente

Grave o tráfego ACP entre o Yokai e um agente de código com --acp-log: como ligar, o que o arquivo contém, os limites e como compartilhá-lo num relato de bug.

Quando um adaptador de agente se comporta mal (trava ao iniciar, responde algo que o Yokai não entende ou para sem motivo visível), as mensagens do [Diagnóstico da execução](/docs/yokai/troubleshooting) podem não bastar. O log do ACP mostra o que realmente passou pelo canal: cada mensagem JSON-RPC que o Tori mandou ao adaptador e recebeu dele, mais a saída de erro do adaptador.

## Ligar

Passe `--acp-log` com um arquivo novo na execução que você quer examinar:

```bash
yokai --acp-log /tmp/acp.jsonl --once          # uma fase, no cockpit ou headless
yokai doctor --acp-log /tmp/acp-doctor.jsonl   # o handshake ACP de cada agente
yokai doctor --probe --acp-log /tmp/acp-probe.jsonl
```

O Yokai imprime uma linha de aviso ao começar:

```text
⚠ ACP log on: /tmp/acp.jsonl will hold prompts, file contents and diffs from this run (secrets masked, nothing else); review it before sharing
```

O cockpit mostra o chip `acp log on` no título do painel do agente enquanto o log está ligado. O modo headless imprime só a linha de aviso.

O log fica desligado se você não passar a flag. Não há chave no `yokai.yml` nem variável de ambiente para ele: um log cheio de prompts não pode ficar ligado por causa de um arquivo no commit ou de um perfil do shell esquecido.

## Onde o arquivo pode ficar

- **Fora do repositório.** O Yokai recusa um caminho dentro do repositório, da pasta do projeto (`.koi/`) ou da pasta de trabalho (`.koi/run/` ou a que você configurou). Tudo ali pode acabar num commit. `/tmp` ou uma pasta na sua home são bons lugares.
- **Um arquivo novo.** Se já existe algo no caminho, um arquivo ou um symlink, o Yokai recusa e não muda nada. O log nunca é acrescentado a um arquivo, nunca sobrescreve e nunca segue um symlink. Escolha um nome novo a cada execução, ou apague o log antigo quando terminar.
- **A pasta precisa existir.** O Yokai não cria pastas.
- **Privado.** No macOS e no Linux, o arquivo é criado só com leitura para o seu usuário.
- **Fora do modo sandbox.** Na sandbox a execução acontece dentro da VM, onde o caminho não existe, então o Yokai recusa a flag. Passe `--host` para rodar aquela execução no host, ou tire a `--acp-log`. O `yokai doctor` sempre roda no host, então pode gravar o log ali.

## O que ele contém

O arquivo é [JSON Lines](https://jsonlines.org/): um objeto JSON por linha. Um exemplo curto:

```json
{"ts":"2026-12-04T10:15:02.120Z","dir":"meta","event":"start","detail":{"file_bytes":67108864,"format":1,"message_bytes":32768,"tori":"1.0.0-alpha.7","warning":"This file holds prompts, …"}}
{"ts":"2026-12-04T10:15:02.121Z","dir":"meta","event":"turn_start","turn":1,"agent":"cursor","role":"coder","detail":{"kind":"turn"}}
{"ts":"2026-12-04T10:15:02.130Z","dir":"sent","turn":1,"agent":"cursor","role":"coder","msg":{"id":"0","jsonrpc":"2.0","method":"initialize","params":{"clientInfo":{"name":"tori"},"protocolVersion":1}}}
{"ts":"2026-12-04T10:15:02.410Z","dir":"received","turn":1,"agent":"cursor","role":"coder","msg":{"id":"0","jsonrpc":"2.0","result":{"protocolVersion":1}}}
{"ts":"2026-12-04T10:15:03.002Z","dir":"stderr","turn":1,"agent":"cursor","role":"coder","line":"warn: token [redacted] expires soon"}
{"ts":"2026-12-04T10:15:09.874Z","dir":"received","turn":1,"agent":"cursor","role":"coder","session":"5c1e…","msg":{"id":"3","jsonrpc":"2.0","result":{"stopReason":"end_turn"}}}
{"ts":"2026-12-04T10:15:09.900Z","dir":"meta","event":"turn_end","turn":1,"agent":"cursor","role":"coder","session":"5c1e…","detail":{"error_kind":null,"ok":true,"stop_reason":"end_turn"}}
{"ts":"2026-12-04T10:16:40.012Z","dir":"meta","event":"end","detail":{"dropped_over_cap":0,"dropped_queue_full":0,"lines":7}}
```

| Campo | Significado |
| --- | --- |
| `ts` | Quando o Tori viu a linha, em UTC com milissegundos |
| `dir` | `sent` (do Tori para o adaptador), `received` (do adaptador para o Tori), `stderr` (a saída de erro do adaptador) ou `meta` |
| `turn` | Um número por conexão com o agente nesta execução. Turnos em paralelo têm números diferentes |
| `agent`, `role` | O agente e o papel do turno (`plan`, `coder`, `judge`, `seal`, …) quando o Yokai sabe |
| `session` | O id da sessão ACP, depois que a sessão abre |
| `msg` | A mensagem JSON-RPC, depois da redação |
| `line` | O texto no lugar da mensagem, quando a linha não é JSON ou foi cortada |
| `truncated`, `bytes` | A mensagem foi cortada; `bytes` é o tamanho original |
| `event`, `detail` | Linhas `meta`: `start`, `turn_start`, `turn_end`, `dropped`, `cap_reached` e `end` |

Cada turno abre a própria conexão com o adaptador, então uma execução pode ter muitos turnos. Os handshakes do doctor aparecem como turnos do tipo `handshake`.

### O que não está nele

- Nada antes de o adaptador iniciar: se o programa do adaptador não existe, o turno falha antes de haver qualquer linha.
- As listagens de modelos do `yokai setup` não são gravadas (setup não é uma execução).
- Os arquivos, logs e o tráfego de rede do próprio adaptador.
- Bytes que não são UTF-8 válido aparecem como `�`, do jeito que o SDK os entrega ao Tori.

## Privacidade: revise antes de compartilhar

**O log contém os seus prompts, o conteúdo dos arquivos que o agente leu e os diffs que ele fez.** É isso que o torna útil, e é por isso que ele vem desligado.

Cada linha passa pela mesma redação que o resto do Yokai antes de ser gravada ([Segurança e privacidade](/docs/koi/security)). Sequências de controle do terminal são removidas. Valores de variáveis de ambiente com nome de segredo e formatos comuns de token (`sk-…`, tokens do GitHub, do Slack, do GitLab e do npm, ids de chave da AWS, `Bearer …`) viram `[redacted]`. Mensagens JSON passam pela redação campo a campo, então um token escrito com escapes do JSON também é pego. O resto fica: código, caminhos de arquivos, prompts, um segredo sem nome ou formato reconhecível.

## Limites de tamanho

- **Uma mensagem:** no máximo 32 KiB por linha. Uma mensagem maior é cortada, termina em `…` e leva `"truncated": true` e o tamanho original em `bytes`.
- **O arquivo inteiro:** no máximo 64 MiB. Quando enche, uma linha `cap_reached` é gravada, as linhas seguintes são contadas e não gravadas, e a linha final `end` diz quantas foram.
- **Nunca mais lento:** o log nunca faz o agente esperar. Se o disco não acompanha, linhas são descartadas e uma linha `dropped` diz quantas. A linha `end` traz os totais.

## Anexar a um relato de bug

1. Reproduza com uma execução curta: `--once`, ou `yokai doctor --acp-log …` para problemas de início e de login.
2. Leia o arquivo antes de compartilhar. O `jq` ajuda: `jq -c 'select(.dir != "meta") | {dir, m: (.msg.method // .msg.result // .line)}' /tmp/acp.jsonl`.
3. Tire o que você não colaria em público: código, caminhos de arquivos, prompts, qualquer segredo que não foi mascarado. Apague linhas inteiras se precisar; cada linha vale sozinha.
4. Anexe o arquivo à issue, com o agente, a versão do adaptador (o `yokai doctor` mostra) e o comando que você rodou.
5. Apague o log quando a issue for fechada.
