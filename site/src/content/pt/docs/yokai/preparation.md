# Automatizar fases

Use o Yokai quando o Junji já tiver dividido o plano em fases e você quiser que o agente rode uma delas com as verificações do projeto. Para continuar manualmente, basta usar `/junji next` no chat.

## Instalar

Instale o driver a partir do repositório do Koi. Antes, instale o Git e a ferramenta de compilação Rust e entre na conta do agente escolhido.

```sh
git clone https://github.com/getkoi/koi.git
cd koi
./install.sh
```

<span id="volte-ao-projeto-que-tem-o-plano"></span>

## Executar

Rode `yokai setup --once` na raiz do seu projeto. **One model** usa um modelo. **Use tiers** permite escolher por complexidade. Selecione o ambiente local ou uma sandbox e confira os comandos dos sensores.

Use **Approve and test** para rodar as verificações propostas. Depois de revisar a avaliação das fases, escolha **Approve and continue**. **Start run** inicia uma fase. **Save and exit** salva a configuração para depois.

Ao terminar, confira o commit e o resultado dos testes. Para seguir com as próximas fases ou definir limites de custo, veja [Executar uma fase](/docs/yokai/run).


## Preparar pelo chat

Se preferir preparar as fases com seu agente de código, instale a skill opcional pelo terminal:

```sh
npx skills add getkoi/koi --skill yokai
```

No chat, use `/yokai sensors` para preparar os [scripts de verificação](/docs/yokai/sensors), `/yokai assess` para avaliar o modelo necessário em cada fase ou `/yokai sandbox` para preparar a [imagem de execução](/docs/yokai/sandbox#preparar-a-imagem).

O assistente do terminal aproveita as verificações já aprovadas. Se os scripts ou o ambiente mudarem, revise os testes novamente. As fases que exigem autorização continuam dependendo da sua aprovação.
