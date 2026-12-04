# Cockpit e modo headless

O mesmo supervisor roda por trás de duas interfaces: um cockpit no terminal, que você acompanha e pode parar, e um fluxo de texto simples para CI ou scripts. Nenhuma delas muda o que o supervisor faz.

## Um supervisor, duas vistas

O supervisor emite eventos: uma fase começou, um ato começou, um sensor falhou, o agente escreveu uma linha. Uma interface só os mostra. Trocar de interface, ou de tema, nunca muda qual fase roda nem como ela é conferida.

| | Cockpit | Headless |
| --- | --- | --- |
| Como iniciar | `yokai` em um terminal | `yokai --headless`, ou qualquer execução cuja saída não seja um terminal |
| Mostra | Lista de fases, fluxo do agente ao vivo, medidor de contexto, vistas Sessions e Deliverable | Uma linha simples por evento, mais o texto do agente |
| Setup | Abre o assistente de preparação quando algo precisa de atenção; `p` o reabre no fim da fase | Nunca pergunta, nunca grava padrões, nunca gera sensores |
| Parar e retomar | `x` para a fase, `r` retoma a mesma execução | Sem controle interativo; rode de novo para continuar |
| Em uma parada definitiva | Mostra HALT com o motivo | Sai com o código `2` |

## O cockpit

O cockpit é somente leitura: ele acompanha o supervisor, mas não dita o ritmo dele. O cabeçalho mostra o agente e o modelo ativos e o custo e os tokens acumulados. A coluna esquerda lista as fases com os tiers delas e as linhas recentes do ledger. O corpo mostra uma de três vistas, alternadas com `w`:

- Cockpit: o fluxo ao vivo do agente na fase atual, com as faixas de Plan, Build e Seal e a contagem de iterações.
- Sessions: cada turno de agente que a fase abriu, agrupado sob a fase, com uma barra de contexto para cada sessão.
- Deliverable: o intervalo de commits que uma fase concluída produziu, como árvore de arquivos e patch destacado.

Abaixo do medidor, o trilho de fases mostra onde a fase está: `plan → coder → sensors → judge → seal → gate`. Ele fica quieto durante a recuperação.

O fluxo do agente não é um arquivo histórico. Ele é limpo a cada fase nova e guarda uma quantidade limitada de texto. O registro durável de cada turno é `.koi/run/sessions.jsonl`.

## Parada e parada definitiva

As duas palavras querem dizer coisas diferentes.

- Parada (Stopped): você apertou `x`, ou o agente estourou o tempo, morreu ou perdeu a conexão. A execução está intacta. Aperte `r` para continuar.
- Parada definitiva (Halt): o contrato quebrou de um jeito que o supervisor não vai ultrapassar: um teto de custo, uma fase com aprovação sem `--allow-gated` ou uma falha com `recovery: false`. Não há `r`. Leia o motivo, corrija a causa e inicie de novo.

Se a máquina perder energia, a próxima execução do `yokai` continua sozinha a partir do status do cartão.

## Headless na prática

O modo headless é o jeito de a execução seguir sem ninguém no terminal: jobs de CI, máquinas remotas, um `nohup` no seu notebook. Ele precisa de um projeto totalmente preparado: sensores revisados, um tier e um motivo para cada fase não concluída e configurações salvas. Se faltar algo, ele para com uma mensagem em vez de perguntar. Rode `yokai doctor` nessa máquina antes.

```bash
yokai --headless --max-cost 25
echo $?   # 0 quando a execução avançou ou terminou, 2 em uma parada definitiva
```

Sem `--once`, ele executa uma fase depois da outra até uma parada ou o fim do quadro. Uma parada imprime `⚠ halt — <motivo>` no stderr. Se o Yokai nem consegue começar, por exemplo porque falta preparação, ele sai com outro código diferente de zero antes de qualquer fase rodar.

O Yokai não manda notificações. O código de saída é o sinal: ligue-o a um alerta seu, ou deixe um job de CI falhar com ele. No modo headless, interrupções do agente viram parada definitiva. Rode de novo para continuar. Não existe flag `--resume`. [Rodar sozinho](/docs/koi/autonomous) tem receitas para `tmux`, `nohup`, alertas e GitHub Actions.

## O que o fluxo do agente mostra

Além do texto do agente, as duas interfaces imprimem uma linha curta para o que o agente informa no caminho:

| Linha | Quando |
| --- | --- |
| `⚙ <título> · <tipo>` | Uma chamada de ferramenta começa |
| `✎ <arquivo>` | Uma edição começa num arquivo conhecido |
| `✎ <arquivo> · +12 −3` | Uma edição termina com um diff; `(preview cut)` quando ele era grande demais para vir inteiro |
| `… ✗ <título> failed` | Uma chamada de ferramenta falha |
| `… plan 2/5 done · now: <passo>` | O agente atualiza o plano |
| `… session title: <título>` | O agente dá nome à sessão |
| `… 4 commands: /test /web …` | O agente lista os comandos de barra |
| `… mode: <modo>` | O modo da sessão muda |
| `… <opção>: <valor>` | Uma opção da sessão muda (o modelo continua na linha `⊙ model:`) |
| `… image block · image/png` | O agente manda algo que não é texto; só o tipo, o formato e o nome aparecem |

Os passos intermediários, como uma chamada que sai de pendente para em andamento, não imprimem nada. Tudo é redigido antes de ser impresso, os diffs são cortados em poucos kilobytes e nada disso vai para o disco.

## O que pode dar errado

- O cockpit parece congelado com `waiting on sensors…`. Uma suíte de testes longa está rodando, e o cockpit baixa a taxa de quadros enquanto espera. Aumente `sensor_timeout_secs` se as suítes realmente levam mais de 15 minutos.
- O medidor de contexto diz `usage at turn end`. O OpenCode só informa o uso quando um turno termina. O Cursor não informa nada, então o medidor mostra o tamanho de janela declarado.
- Um job headless sai na hora. Rode `yokai doctor` na mesma máquina. Ele lista o que falta preparar.

[Painel do terminal](/docs/yokai/tui) lista cada tecla e cada vista.
