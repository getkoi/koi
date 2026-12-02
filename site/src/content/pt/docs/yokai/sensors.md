# Sensores e testes

Cada sensor roda uma verificação do projeto. Na preparação, você escolhe os comandos e testa os scripts. Durante a execução, o Yokai usa esses mesmos scripts para conferir o trabalho do agente.

## Escolha os comandos

Consulte os testes do projeto, as instruções do repositório e a configuração de CI. Para cada verificação, identifique o comando, o diretório em que ele roda e as dependências necessárias. Se o plano exigir um teste que ainda não existe, registre essa pendência antes de aprovar o conjunto.

## Revise e experimente

Em **Sensors**, confira os scripts propostos. Escolha **Approve and test** para testar cópias no ambiente escolhido. Um teste que detecta um defeito está cumprindo seu papel. Corrija o problema e rode o mesmo comando. Se mudar o ambiente, teste novamente os sensores existentes.

## Durante a execução

O Yokai lê os scripts de `.koi/sensors/` em ordem de nome e para na primeira falha. Para reproduzir o resultado, rode o script a partir da raiz do repositório. Para um projeto com um sensor chamado `30-cargo-test.sh`, o comando é:

```sh
bash .koi/sensors/30-cargo-test.sh
```

Cada script deve retornar zero somente quando a verificação passar. Instale as dependências durante a preparação do ambiente. As [receitas](/receitas) trazem exemplos por linguagem.
