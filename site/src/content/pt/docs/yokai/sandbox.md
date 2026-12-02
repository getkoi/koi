# Sandboxes

Use uma sandbox quando quiser rodar o agente e os testes em um ambiente Linux preparado para o projeto. A imagem define o que estará instalado. A sandbox é o ambiente que o Yokai cria a partir dessa imagem e pode reutilizar nas próximas execuções.

## Preparar a imagem

Na raiz do projeto, abra o assistente pelo terminal:

```sh
yokai setup
```

Em **Environment**, escolha Docker Sandboxes ou Apple Container. O Docker precisa do Docker Desktop em execução e da ferramenta `sbx`. Para usar o Apple Container, inicie o serviço com `container system start`.

Revise a receita em `.koi/Dockerfile.sandbox`. Ela deve instalar o agente escolhido e as ferramentas usadas pelos [sensores](/docs/yokai/sensors). Se uma ferramenta só estiver instalada no seu computador, os testes podem falhar dentro da sandbox. Com vários agentes configurados, inclua todos na imagem.

O assistente salva o ambiente em `.koi/yokai.yml`. Neste exemplo, o nome da imagem é `koi-projeto`. Escolha o nome do seu projeto e use a mesma tag ao construir a imagem.

```yaml
sandbox:
  enabled: true
  backend: docker
  image: koi-projeto
```

Para usar Apple Container, troque `docker` por `apple`. Nesse backend, a máquina é criada com 8 GB de memória e quatro CPUs por padrão. Os campos `memory` e `cpus` permitem ajustar esses valores. A configuração e a receita ficam em `.koi/` para uso em trabalhos futuros. As [receitas de sandbox](/receitas#sandboxes) trazem exemplos por ambiente.

## Iniciar a sandbox

No assistente, **Approve and build** constrói a imagem revisada e substitui a sandbox nomeada, se já existir. Se preferir construir a imagem pelo terminal, use apenas o comando do backend escolhido.

**Docker Sandboxes**

```sh
sbx login
docker build -f .koi/Dockerfile.sandbox -t koi-projeto .
```

**Apple Container**

```sh
container system start
container build -f .koi/Dockerfile.sandbox -t koi-projeto .
```

Para experimentar uma fase, rode o comando abaixo no repositório que contém o plano. Selecione **Start run** quando o agente estiver autenticado e os sensores estiverem aprovados no ambiente escolhido.

```sh
yokai setup --once
```

O Yokai cria ou reutiliza a sandbox nomeada. Dentro dela, o agente acessa o repositório no mesmo caminho que você usa no computador. As mudanças aparecem diretamente na sua cópia de trabalho. O ambiente também pode acessar a rede.

## Conferir o ambiente

Depois que a sandbox existir, confira se o agente está disponível dentro dela:

```sh
yokai doctor --probe
```

No Docker, você pode configurar as credenciais pelo `sbx`. No Apple Container, entre na conta do agente dentro da própria sandbox. O teste de autenticação feito no host verifica a conta local. Para o OpenCode, por exemplo, abra o agente com `container exec -it NOME_DA_SANDBOX opencode` e use `/connect`.

## Atualizar a sandbox

Mudou o agente, uma dependência dos testes ou o tamanho da máquina Apple? Revise a receita e recrie a sandbox pelo assistente. Construir outra imagem com a mesma tag deixa a instância anterior em execução com o ambiente antigo. Ao substituir a instância, pode ser necessário entrar na conta do agente novamente. Confira os sensores no novo ambiente antes de continuar.

Para alguma tarefa de preparação que precisa rodar dentro de cada nova sandbox, use `.koi/sandbox-setup.sh`. O Yokai executa esse script uma vez por instância. A instalação do agente e das ferramentas de teste fica no Dockerfile.

## Rodar no host

Se quiser executar uma fase diretamente no computador, confira se o agente está autenticado e se os testes rodam ali. Para usar o host apenas nessa chamada:

```sh
yokai --host --once
```

A próxima execução volta a usar o ambiente salvo no projeto. Para adotar o host como padrão, defina `sandbox.enabled` como `false`. Se o agente ou algum teste falhar na inicialização, consulte o [diagnóstico do Yokai](/docs/yokai/troubleshooting).
