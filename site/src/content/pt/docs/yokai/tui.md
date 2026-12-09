# Cockpit

O layout do cockpit, as três vistas, todas as teclas e o que o medidor e o trilho da fase mostram durante uma execução.

O `yokai` sem argumentos abre o cockpit quando a saída padrão é um terminal. O cockpit acompanha o supervisor, mas não dita o ritmo dele. [Cockpit e modo headless](/docs/architecture/interfaces) compara o cockpit com o modo de texto simples.

Use uma fonte monoespaçada nítida, como a SF Mono no macOS. O cockpit desenha na grade de células do terminal e não consegue carregar fontes.

## Layout

| Região | O que mostra |
| --- | --- |
| Cabeçalho | O agente e o modelo ativos, o custo e os tokens acumulados, e o tema |
| Coluna esquerda | As fases com os tiers, e as linhas recentes do ledger com resultado e custo |
| Medidor | O uso da janela de contexto na sessão atual, do verde ao âmbar e ao vermelho |
| Trilho da fase | `plan → coder → sensors → judge → seal → gate`, com a estação atual marcada. Fica em silêncio durante a recuperação |
| Corpo | A vista atual |
| Rodapé | Setup, Stop ou Resume, View, Theme, Quit |

Terminais largos mostram cartões de Plan, Build e Seal acima da atividade ao vivo, com a contagem de iterações do Build. Os estreitos empilham o resumo acima do fluxo.

Duas regras de leitura: o rótulo de ferramenta mostra a última chamada que o agente informou, o que não prova que ela ainda está rodando, e um traço significa que o agente não informou aquele número.

## Vistas

O `w`, ou o botão View, alterna entre três vistas.

| Vista | O que mostra | Teclas |
| --- | --- | --- |
| Cockpit | O fluxo do agente na fase atual: texto, pensamentos, chamadas de ferramenta, edições de arquivo e faixas de ato. Ele é limpo a cada fase nova e guarda uma quantidade limitada de texto | As setas rolam |
| Sessions | Cada turno que a fase abriu, agrupado por fase, cada um com a barra de contexto da sua sessão | Setas para cima e para baixo, Page Up, Page Down ou a roda do mouse rolam. End volta ao vivo. Em terminais altos, as setas laterais escolhem um turno para o inspetor |
| Deliverable | O intervalo de commits que uma fase concluída produziu, como árvore de arquivos e patch destacado. O status da verificação aparece separado da existência do commit | Tab alterna entre árvore e patch, Enter abre o patch de um arquivo, as setas laterais o rolam e Escape volta à árvore |

O fluxo não é um log. O registro durável de cada turno é o `.koi/run/sessions.jsonl`.

## Teclas

| Tecla | Ação |
| --- | --- |
| Qualquer tecla na abertura | Pula para o cockpit |
| `w` | Alterna as vistas |
| `t` | Alterna os temas |
| `p` | Abre o setup enquanto a execução está parada. Durante uma fase, espera a fase terminar |
| `x` | Para a fase em andamento. `x` de novo encerra o agente na hora |
| `r` | Retoma uma execução em STOPPED a partir dos mesmos arquivos |
| `q`, `Esc` | Pede para sair. `y` confirma e para o agente do mesmo jeito, e `n` cancela |
| `↑` `↓` `←` `→` | Rolam o fluxo ou o deliverable |
| `PgUp` `PgDn` | Avançam uma página |
| Shift + roda do mouse | Rola para os lados |

Os botões do rodapé aceitam clique. Stop aparece só enquanto uma fase roda, e Resume só enquanto a execução está parada. Um HALT não mostra nenhum dos dois, porque o `r` não continua um contrato quebrado: corrija a causa e rode de novo. [Rodar as fases](/docs/yokai/run#pare-uma-execução) descreve o que uma parada faz com o agente.

## Medidor de contexto

O medidor depende do que o agente informa.

| Agente | O que o medidor mostra |
| --- | --- |
| Claude Code | O uso ao vivo, pelas atualizações de uso do ACP |
| OpenCode | O uso no fim de cada turno, então pode aparecer `usage at turn end` |
| Cursor | O tamanho declarado da janela do modelo, porque o Cursor não envia uso |

O total do cabeçalho e o ledger são a referência para o custo.

Com a economia de tokens, vários turnos dividem uma sessão, e toda linha daquela sessão mostra a leitura mais recente. A compactação pode baixar a leitura, e uma sessão nova começa sem valor conhecido.

## Temas

| Tema | Cores |
| --- | --- |
| `terminal` (padrão) | As do seu terminal |
| `yoru` (noite), `hiru` (dia) | Fundos próprios, para o cockpit ficar legível em qualquer terminal |

`yoi` e `asa` são apelidos de `yoru`. Defina o tema inicial com `--theme` ou `YOKAI_THEME`, e alterne com `t`. Os temas nunca mudam o que o supervisor faz.

## O que pode dar errado

| O que você vê | O que significa |
| --- | --- |
| O fluxo está quieto, com `waiting on sensors…` | Uma verificação longa está rodando, e o cockpit baixa a taxa de quadros enquanto espera. Aumente o `sensor_timeout_secs` se as verificações realmente levam mais de 15 minutos |
| `HALT: agent turn … timed out` | O turno passou do `agent_timeout_secs`, 30 minutos por padrão. Aumente o valor, ou descubra por que o agente travou |
| A lista de fases mostra um tier antigo depois de você mudar as configurações | Os rótulos de tier usam as configurações resolvidas ao iniciar. Reinicie o Yokai para pegar as novas |
