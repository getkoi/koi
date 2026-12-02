# Configurar o projeto

No Koi, a configuração fica junto do trabalho. O Junji lê as instruções e os comandos de teste do repositório. Se você usar o Yokai para executar as fases, ele lê também as preferências de execução em `.koi/yokai.yml`.

## Definir como o agente deve trabalhar

Abra o agente na raiz do repositório e rode `/junji begin` para um trabalho novo. Ele consulta as instruções do projeto e prepara `.koi/run/CONTEXT.md`. Se já houver um trabalho em andamento, abra esse arquivo para conferir as regras em vigor.

Durante o planejamento, diga quais instruções devem valer em todas as fases. Por exemplo, se sua equipe revisa os commits antes de enviá-los:

```text
/junji plan Use os comandos de teste que já existem no projeto.
Faça os commits localmente e deixe o push para mim.
Antes de começar, me mostre como você vai verificar cada fase.
```

Confira três seções em `.koi/run/CONTEXT.md`:

| Seção | O que conferir |
| --- | --- |
| `Verification bar` | Os comandos que precisam passar e o diretório em que cada um roda. A seção `Toolchain` lista o que o agente encontrou; durante o plano você escolhe o que será obrigatório. |
| `Standing overrides` | As instruções que continuam valendo quando outro agente assume, como a branch de trabalho e a política de push. |
| `Deliverable spec model` | Onde o Junji deve escrever a documentação final, em qual formato e com quais seções. |

Use `Skills` para conferir as skills que o agente deve consultar em cada situação. Se houver uma interface, `Design contract` aponta para o documento de design desse trabalho. Para uma regra que também deve valer em trabalhos futuros, registre-a nas instruções permanentes do repositório, como `AGENTS.md`. O próximo `begin` poderá encontrá-la ali.

## Escolher onde salvar cada ajuste

| O que você quer mudar | Onde fica |
| --- | --- |
| Regras, testes obrigatórios e formato da entrega atual | `.koi/run/CONTEXT.md` |
| Agente, modelos, limites de tempo e ambiente padrão do Yokai | `.koi/yokai.yml` |
| Uma preferência do Yokai só para o plano atual | `.koi/run/yokai.yml` |
| Verificações automáticas do Yokai | Scripts em `.koi/sensors/`, com revisão pelo assistente |
| Ferramentas instaladas na sandbox | Receita em `.koi/Dockerfile.sandbox` e tag da imagem em `.koi/yokai.yml` |

Para trocar a ordem das fases, peça [`refine`](/docs/junji/refine). O quadro registra o andamento do trabalho e a próxima ação. Ao aceitar a entrega e confirmar `consolidate`, o Junji remove `.koi/run/`. As configurações, os sensores e a receita da imagem que ficam diretamente em `.koi/` continuam disponíveis.

## Configurar a máquina de execução

Se for automatizar as fases, comece por [Configurar o Yokai](/docs/yokai/configuration). Ali você escolhe os modelos e o ambiente, define os limites e confere qual valor vale para a próxima execução.

Na máquina que prepara os binários Linux, `KOI_DATA_DIR` permite trocar a pasta de dados usada pela instalação e pelo lançador de sandboxes. O padrão é `~/.local/share/koi`. Se mudar essa pasta, use o mesmo valor na instalação e na execução. Já `KOI_LINUX_BUILD_BACKEND` escolhe o backend do script que compila esses binários. Ele aceita `docker`, `sbx` ou `container`. O backend da sandbox do projeto é uma escolha separada, em [Sandboxes](/docs/yokai/sandbox).
