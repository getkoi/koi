# Cockpit e modo headless

O mesmo supervisor roda por trás de duas interfaces: um cockpit no terminal, que você acompanha e pode parar, e um fluxo de texto simples para CI ou scripts. Nenhuma das duas muda o que o supervisor faz.

O supervisor emite eventos: uma fase começou, um ato começou, um sensor falhou, o agente escreveu uma linha. Uma interface só mostra esses eventos. Trocar de interface, ou de tema, nunca muda qual fase roda nem como ela é conferida.

<figure class="diagram" aria-labelledby="dg-views-caption">
<figcaption id="dg-views-caption">Um supervisor, duas vistas</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-views-caption">
<svg viewBox="0 0 560 200" width="560" height="200" role="img" aria-labelledby="dg-views-title dg-views-desc">
<title id="dg-views-title">O supervisor alimenta duas interfaces</title>
<desc id="dg-views-desc">O supervisor envia os mesmos eventos a duas interfaces. O cockpit serve a uma pessoa que acompanha e pode parar a execução. O headless serve a CI, servidores e scripts.</desc>
<defs><marker id="dg-views-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box is-solid" x="200" y="16" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="40">Supervisor</text>
<path class="dg-line" d="M280 68V96H120V116" marker-end="url(#dg-views-head)"/>
<path class="dg-line" d="M280 96H440V116" marker-end="url(#dg-views-head)"/>
<text class="dg-note is-start" x="296" y="82">eventos</text>
<rect class="dg-box" x="40" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="120" y="144">Cockpit</text>
<text class="dg-note" x="120" y="184">você acompanha e para</text>
<rect class="dg-box" x="360" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="440" y="144">Headless</text>
<text class="dg-note" x="440" y="184">CI, servidores, scripts</text>
</svg>
</div>
</figure>

| | Cockpit | Headless |
| --- | --- | --- |
| Como iniciar | `yokai` em um terminal | `yokai --headless`, ou qualquer execução cuja saída padrão não é um terminal |
| O que mostra | A lista de fases, o fluxo ao vivo do agente, o medidor de contexto e as vistas Sessions e Deliverable | Uma linha simples por evento, mais o texto do agente |
| Setup | Abre o assistente de preparação quando algo pede atenção. O `p` reabre na próxima troca de fase | Nunca pergunta, nunca grava padrões, nunca gera sensores |
| Parar e retomar | O `x` para a fase, e o `r` retoma a mesma execução | Sem controle interativo. Rode de novo para continuar |
| Em uma parada definitiva | Mostra HALT com o motivo | Sai com o código `2` |

## O cockpit

O cockpit é somente leitura: ele acompanha o supervisor, mas não dita o ritmo dele. O cabeçalho mostra o agente e o modelo ativos, com o custo e os tokens acumulados. A coluna da esquerda lista as fases com os tiers e as linhas recentes do ledger. O corpo mostra uma de três vistas, que o `w` alterna.

| Vista | O que mostra |
| --- | --- |
| Cockpit | O fluxo ao vivo do agente na fase atual, com as faixas de Plan, Build e Seal e a contagem de iterações |
| Sessions | Cada turno de agente que a fase abriu, com uma barra de contexto por sessão |
| Deliverable | O intervalo de commits que uma fase concluída produziu, como árvore de arquivos e patch destacado |

Abaixo do medidor, o trilho da fase mostra onde ela está: `plan → coder → sensors → judge → seal → gate`. Ele fica em silêncio durante a recuperação.

O fluxo do agente não é um arquivo histórico. Ele é limpo a cada fase nova e guarda uma quantidade limitada de texto. O registro durável de cada turno é o `.koi/run/sessions.jsonl`.

## Parada e parada definitiva

As duas expressões querem dizer coisas diferentes.

| | Parada (Stopped) | Parada definitiva (Halted) |
| --- | --- | --- |
| Causa | Você apertou `x`, ou o agente estourou o tempo, morreu ou perdeu a conexão | O supervisor não passa deste ponto: um teto de custo, uma fase com aprovação sem `--allow-gated`, ou uma falha com `recovery: false` |
| A execução | Intacta | Encerrada, com um motivo |
| O que fazer | Aperte `r` para continuar | Leia o motivo, corrija a causa e rode de novo |

Se a máquina ficar sem energia, a próxima execução do `yokai` continua sozinha a partir do status do cartão.

## Headless na prática

O headless é o jeito de uma execução seguir sem ninguém no terminal: jobs de CI, máquinas remotas, um `nohup` no seu notebook. Ele nunca pergunta nada. Se faltar preparação, ele para com uma mensagem antes de qualquer fase rodar.

Sem `--once`, ele executa uma fase depois da outra até uma parada definitiva ou o fim do quadro. Como ninguém está olhando, as interrupções do agente viram paradas definitivas, e o código de saída é o único sinal.

[Execução autônoma](/docs/koi/autonomous) traz a preparação, as flags, os códigos de saída e receitas para `tmux`, `nohup`, alertas e GitHub Actions.

## O que o fluxo do agente mostra

Além do texto do agente, o cockpit guarda um modelo pequeno do que o agente informa no caminho ([ADR-0069](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0069-tori-progress-events-tool-call-lifecycle-bounded-and-coalesced.md)):

- **Chamadas de ferramenta.** Uma linha por chamada, reescrita no lugar conforme a chamada avança: `·` pendente, `⚙` rodando (`✎` numa edição), `✓` pronta, `✗` falhou, `⊘` cancelada. A linha mostra o título final que o agente deu, o arquivo e, numa edição, as contagens (`+12 −3`, ou `new file +40`) com até quatro linhas alteradas embaixo. `· preview cut` quer dizer que algumas linhas ficaram de fora.
- **Chamadas canceladas.** Uma chamada ainda aberta quando o turno termina (concluído, abortado ou encerrado à força) fica marcada `⊘ … · cancelled`.
- **Plano.** Uma lista só (`☰ plan 2/5 done · now: <passo>`, depois linhas `[x]`, `[~]`, `[ ]`), mantida no fim do fluxo e trocada a cada atualização.
- **Título da sessão, modo e comandos.** Aparecem no título do painel do agente (`“Fix the parser” · mode code · 12 cmds`), não como linhas do fluxo.
- **Outras atualizações.** Uma opção da sessão que muda ou um bloco que não é texto (`image block · image/png`) imprime uma linha `…`.

O headless imprime linhas compactas:

| Linha | Quando |
| --- | --- |
| `⚙ <título> · execute` | Um comando ou download começa a rodar |
| `✓ <título>` | Uma chamada de ferramenta termina |
| `✎ <título> · <arquivo> · +12 −3` | Uma edição termina |
| `✗ <título> · failed` | Uma chamada de ferramenta falha |
| `⊘ <título> · cancelled` | O turno terminou antes da chamada |
| `☰ plan 2/5 done · now: <passo>` | O agente atualiza o plano |
| `◆ session title: <título>` | O agente dá nome à sessão |
| `… 4 commands available` | O número de comandos de barra muda |
| `… mode: <modo>` | O modo da sessão muda |
| `… <opção>: <valor>` | Uma opção da sessão muda |

Tudo perde as sequências de controle do terminal antes de ser impresso, e nada disso vai para o disco, exceto o título da sessão, que o `sessions.jsonl` guarda (também limpo) junto com o motivo de parada do turno. A memória é limitada: 64 chamadas por turno (as concluídas saem primeiro), 12 linhas de plano, 4 linhas de prévia com 160 caracteres, dentro do limite de linhas e bytes que o fluxo já tinha. O quadro `--json` não muda; ele informa o progresso dos cards, não a atividade do agente ([ADR-0063](https://github.com/getkoi/koi/blob/main/crates/yokai/docs/adr/0063-json-board-progress.md)).

## O que pode dar errado

| O que você vê | O que significa |
| --- | --- |
| O cockpit parece travado em `waiting on sensors…` | Uma suíte de testes longa está rodando, e o cockpit baixa a taxa de quadros enquanto espera. Aumente o `sensor_timeout_secs` se as suítes realmente levam mais de 15 minutos |
| O medidor de contexto diz `usage at turn end` | O OpenCode só informa o uso quando um turno termina. O Cursor não informa, então o medidor mostra o tamanho declarado da janela |
| Um job headless sai na hora | Rode `yokai doctor` na mesma máquina. Ele lista o que falta preparar |

[Cockpit](/docs/yokai/tui) lista todas as teclas e vistas.
