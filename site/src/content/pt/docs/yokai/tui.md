# Painel do terminal

O layout do cockpit, as três vistas, cada tecla e o que o medidor e o trilho de fases mostram durante uma execução.

O `yokai` sem argumentos abre o cockpit quando a saída é um terminal. Ele acompanha o supervisor e não dita o ritmo dele. Para texto simples, use `--headless`. [Cockpit e modo headless](/docs/architecture/interfaces) compara os dois.

Use uma fonte monoespaçada nítida, como a SF Mono no macOS. O cockpit desenha na grade de células do terminal e não consegue carregar fontes.

## Layout

| Região | Mostra |
| --- | --- |
| Cabeçalho | Agente e modelo ativos, custo e tokens acumulados, tema |
| Coluna esquerda | As fases com os tiers delas e as linhas recentes do ledger, com resultado e custo |
| Medidor | Uso da janela de contexto na sessão atual, de verde a âmbar a vermelho |
| Trilho de fases | `plan → coder → sensors → judge → seal → gate`, com a estação atual marcada; fica quieto durante a recuperação |
| Corpo | A vista atual |
| Rodapé | Setup, parar ou retomar, View, Theme, Quit |

Terminais largos mostram os cartões de Plan, Build e Seal acima da atividade ao vivo, com a contagem de iterações do Build. Os estreitos empilham o resumo acima do fluxo. Um rótulo de ferramenta mostra a última chamada que o agente informou, não prova que ela ainda está rodando. Um traço quer dizer que o agente não informou aquele número. Quando a execução começou com `--acp-log`, o título do painel do agente mostra o chip `acp log on`: o tráfego está sendo gravado naquele arquivo ([Depurar um adaptador de agente](/docs/yokai/debugging)).

## Vistas

`w`, ou o botão View, alterna entre três vistas.

- Cockpit: o fluxo do agente na fase atual, com texto, pensamentos, chamadas de ferramenta, edições de arquivo e faixas de ato. Ele é limpo a cada fase nova e guarda uma quantidade limitada de texto.
- Sessions: cada turno que a fase abriu (Plan, cada turno do coder e do juiz, Seal), agrupado por fase, cada um com a barra de contexto da sua sessão. Setas para cima e para baixo, Page Up e Page Down ou a roda do mouse rolam a lista. End volta ao vivo. Em terminais altos, as setas laterais escolhem um turno para o inspetor.
- Deliverable: o intervalo de commits que uma fase concluída produziu, como árvore de arquivos e patch destacado. Tab alterna entre árvore e patch, Enter abre o patch de um arquivo, as setas laterais o rolam e Escape volta à árvore. O status da verificação aparece separado da existência do commit.

O fluxo não é um log. O registro durável de cada turno é `.koi/run/sessions.jsonl`.

## Teclas

| Tecla | Ação |
| --- | --- |
| qualquer tecla na abertura | Pula para o cockpit |
| `w` | Alterna as vistas |
| `t` | Alterna os temas |
| `p` | Abre o setup com a execução parada; durante uma fase, espera a fase terminar |
| `x` | Para a fase em andamento: pede ao agente que pare (`stopping…`, até 11 s) e mostra STOPPED; `x` de novo encerra na hora |
| `r` | Retoma uma execução STOPPED a partir dos mesmos arquivos |
| `q`, `Esc` | Pede para sair; `y` confirma e para o agente do mesmo jeito (o cockpit fecha quando ele parar; `q` de novo força), `n` cancela |
| `↑` `↓` `←` `→` | Rolam o fluxo ou a entrega |
| `PgUp` `PgDn` | Página |
| Shift + roda | Rola para os lados |

Os botões do rodapé são clicáveis. Stop só aparece enquanto uma fase roda (vira `x force stop` enquanto para), e Resume só com a execução parada. Um HALT não mostra nenhum dos dois: `r` não continua um contrato quebrado. Corrija a causa e inicie de novo.

## Medidor de contexto

O medidor se atualiza ao vivo quando o agente envia atualizações de uso por ACP, como faz o Claude Code. O OpenCode informa o uso no fim de cada turno, então o medidor pode mostrar `usage at turn end`. O Cursor não envia nada, e o medidor mostra o tamanho de janela declarado do modelo. O total do cabeçalho e o ledger são a referência de custo.

Com a economia de tokens, vários turnos dividem uma sessão. Cada linha dessa sessão mostra a leitura mais recente. A compactação pode baixá-la. Uma sessão nova começa desconhecida.

## Temas

`terminal` (o padrão) usa as cores do seu terminal. `yoru` (noite) e `hiru` (dia) trazem fundos próprios, para o cockpit ficar legível em qualquer terminal. `yoi` e `asa` são apelidos de `yoru`. Defina o tema inicial com `--theme` ou `YOKAI_THEME`. `t` alterna `terminal → yoru → hiru`. Os temas nunca mudam o que o supervisor faz.

## O que pode dar errado

- O fluxo fica quieto com `waiting on sensors…`. Uma verificação longa está rodando, e o cockpit baixa a taxa de quadros enquanto espera. Aumente `sensor_timeout_secs` se as verificações realmente precisam de mais de 15 minutos.
- `HALT: agent turn … timed out`. O turno passou de `agent_timeout_secs` (30 minutos por padrão). Aumente o valor, ou descubra por que o agente travou.
- A lista de fases mostra um tier antigo depois que você mudou as configurações de execução. Os rótulos de tier usam as mesmas configurações resolvidas da execução e as mantêm durante as atualizações de progresso. Reinicie o Yokai para pegar as configurações novas.
