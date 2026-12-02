# Configurar o projeto

Decida onde cada regra fica: em CONTEXT.md para esta mudança, nas instruções de agente do repositório para todas as mudanças, ou em .koi/yokai.yml para o jeito como o Yokai executa.

O Koi lê a configuração de arquivos do repositório. Não existe configuração global. O Junji pega as regras do projeto e os comandos de teste em `.koi/run/CONTEXT.md`. O Yokai acrescenta as configurações dele em `.koi/yokai.yml`.

## Diga a todo agente como trabalhar

`/junji begin` lê as instruções do repositório (`AGENTS.md`, `CLAUDE.md`, `.cursor/rules` e parecidos) e preenche `.koi/run/CONTEXT.md` com o que encontra. Durante o `/junji plan`, diga quais regras valem para todas as fases:

```text
/junji plan Use os comandos de teste que já existem neste repositório.
Faça commits locais e deixe o push comigo.
Mostre como vai verificar cada fase antes de começar.
```

Depois confira estas seções do `CONTEXT.md`:

| Seção | O que conferir |
| --- | --- |
| Verification bar | Os comandos que precisam passar e a pasta em que cada um roda. `Toolchain` lista o que o `begin` encontrou. A barra é o que você escolheu. |
| Standing overrides | Regras que todo agente precisa seguir, como a branch e a política de push. |
| Skills | Arquivos `SKILL.md` do repositório e os papéis que precisam segui-los (`next`, `coder`, `judge`, `seal`, `design`, `plan`). |
| Deliverable spec model | Onde o `consolidate` grava o documento final, em que formato e com que estrutura. |
| Design contract | Aponta para `.koi/run/DESIGN.md` quando a mudança tem interface. |

O `CONTEXT.md` vale para um trabalho. Para manter uma regra nos próximos, escreva-a nas instruções permanentes do repositório, como `AGENTS.md`, onde o próximo `begin` vai encontrá-la.

## Onde fica cada configuração

| O que você quer | Onde fica |
| --- | --- |
| Requisitos, verificações e formato de entrega desta mudança | `.koi/run/CONTEXT.md` |
| Regras para todas as mudanças futuras | `AGENTS.md` ou o arquivo de instruções do seu agente |
| Agente, modelos, timeouts e ambiente padrão do Yokai | `.koi/yokai.yml` |
| Uma configuração do Yokai só para este trabalho | `.koi/run/yokai.yml` |
| Verificações que o Yokai roda | Scripts em `.koi/sensors/`, revisados no setup |
| Ferramentas dentro da sandbox | `.koi/Dockerfile.sandbox`, com a tag da imagem em `.koi/yokai.yml` |
| Ordem e escopo das fases | `/junji refine` (grava o `BOARD.json`) |

O `consolidate` remove `.koi/run/`. Tudo o que está direto em `.koi/` continua.

## Exemplo: uma regra, três lugares

A sua equipe nunca faz push a partir de um agente. Ponha "faça commit local, nunca faça push" no `AGENTS.md` para que todo trabalho herde a regra. Durante o `plan`, peça ao Junji para registrá-la em `CONTEXT.md › Standing overrides` na execução atual. O prompt de Seal do Yokai manda o agente respeitar as diretrizes permanentes, então as fases sem supervisão também seguem a regra.

## Configurações na máquina que roda o Yokai

As configurações do Yokai estão em [Configurar o Yokai](/docs/yokai/configuration). Três variáveis de ambiente importam no modo sandbox:

- `KOI_DATA_DIR` muda onde o lançador da sandbox guarda o `yokai` para Linux que ele baixa. O padrão é `~/.local/share/koi`.
- `YOKAI_LINUX_BINARY` aponta o lançador para um `yokai` para Linux que você mesmo compilou. Ele tem prioridade sobre as cópias guardadas e baixadas.
- `KOI_LINUX_BUILD_BACKEND` escolhe o backend que `scripts/build-linux-artifacts.sh` usa em um clone do koi: `docker`, `sbx` ou `container`. Ela não escolhe o backend de sandbox do projeto. Esse é `sandbox.backend` em `.koi/yokai.yml`.

## O que pode dar errado

- Uma regra que você deu no chat não é seguida quando as fases rodam sozinhas. Ela só existia no chat. Peça ao agente para registrá-la em Standing overrides.
- A barra lista um comando que ainda não existe. Faça da primeira fase uma fase de bootstrap que o cria. Nenhuma fase passa enquanto ele não existir.
- O Yokai pede uma nova revisão das verificações depois que você editou o `CONTEXT.md`. Você mudou a seção Verification bar. Edições em outras seções não pedem revisão.
