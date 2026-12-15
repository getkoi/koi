# O comando /koi

O que o /koi faz em cada estado de um projeto: para qual verbo do Junji ou operação do Yokai ele encaminha, o que recomenda e o que continua sendo decisão sua.

`/koi` é a skill de entrada. Você digita o comando com a mudança que quer, e ele lê em que ponto o projeto está e encaminha para o verbo do Junji ou a operação do Yokai que vem a seguir. Ele mesmo não planeja nem executa nada.

```text
/koi <a mudança que você quer>
/koi                             # continua de onde o projeto está
```

No Codex o comando é `$koi`. [Uma run com o /koi](/guias/koi-run) acompanha uma do começo ao fim.

## O que ele lê

| Comando | O que diz à skill |
| --- | --- |
| `koi --version` | Se o koi está instalado |
| `koi board status` | Se existe um plano, quantas fases estão prontas e qual é a próxima |

## Para onde ele encaminha

Vale a primeira linha que se aplica.

| Estado do projeto | O que o `/koi` faz |
| --- | --- |
| O koi não está instalado | Pede um sim e segue o [guia de instalação para agentes](https://www.getkoi.dev/install.md) |
| Sem plano, e você passou uma mudança | Planeja com o Junji: `begin`, `plan`, `refine` |
| Sem plano e sem mudança | Pergunta o que você quer mudar e que resultado espera |
| Um plano em andamento, e você passou uma mudança nova | Mostra o progresso e pergunta se termina o trabalho atual primeiro. Um repositório guarda um projeto Junji |
| Um plano sem nenhuma fase rodada | Roda a primeira fase no chat com `next`, mostra o commit e pergunta se ficou como você esperava |
| Algumas fases prontas, outras por fazer | Pergunta quem roda o resto. Veja abaixo |
| Todas as fases prontas | Com uma mudança nova, adiciona com `iterate`. Sem mudança, diz qual é a próxima ação do quadro, que é sua para enviar |

## Quem roda o resto

O Junji é o padrão: o plano e a primeira fase sempre rodam no chat. Para as fases que faltam, o `/koi` pergunta e recomenda:

| Opção | Recomendada quando | Rota |
| --- | --- | --- |
| Esta conversa | Faltam três fases ou menos | `/junji goal` |
| Yokai | Faltam mais, ou você quer sair de perto, um teto de gasto, ou cada fase verificada por um processo separado | A operação `/yokai steer`. Um projeto não preparado passa antes pelo `/yokai setup` |

A recomendação é um padrão, e a escolha é sua a cada vez.

## O que continua sendo seu

O `/koi` encaminha; a skill para onde ele encaminha pede as suas decisões, no chat:

- o plano e as verificações que provam cada fase;
- tudo o que é instalado na sua máquina, e todo login;
- o agente e o modelo que o Yokai dirige, e um teto de gasto;
- cada fase com gate, um sim por fase;
- `/junji consolidate`, `/junji review` e `/junji iterate` no fim do quadro.

## De onde ele vem

O `koi setup` instala a skill em todo agente que recebe o Junji, e o `koi update` a adiciona a uma instalação anterior a ela. O `koi doctor` a lista como `koi` em Skills. Nada depende dela: todo verbo do Junji e toda operação do Yokai continuam funcionando quando digitados à mão.

Sem o `koi setup`, `npx skills add getkoi/koi --skill koi` a instala, e no Claude Code `/plugin install koi@getkoi`.
