# Executar e retomar fases

Com o plano preparado, abra o terminal na raiz do repositório. Para acompanhar uma fase do começo ao fim, rode:

```sh
yokai --once
```

Para seguir com as fases disponíveis, use `yokai`. Se uma fase exigir aprovação, a execução para até que você autorize o trabalho.

## O que conta como pronto

Para avançar, o Yokai procura quatro sinais no repositório:

- O quadro indica que a fase terminou.
- Há um commit com as alterações daquela fase.
- Todos os sensores (os scripts que verificam a mudança) passaram.
- O Git indica que a árvore de trabalho está limpa, sem mudanças pendentes.

## Sessões e retomada

O agente pode abrir várias conversas durante uma fase. Por padrão, cada nova conversa lê do disco o contexto de que precisa. Se a execução for interrompida, abra o mesmo repositório e rode:

```sh
yokai
```

O Yokai consulta o estado da fase para saber se deve retomar a implementação ou registrar o resultado. O arquivo `.koi/run/sessions.jsonl` mostra as chamadas ao agente. Para saber se a fase terminou, confira também o quadro e o commit.

### Reutilizar contexto

Use `yokai --token-savings` para reaproveitar a conversa de implementação dentro da mesma fase. A revisão usa outra conversa e é obrigatória nesse modo.

## Limites da execução

Use `--max-cost` para definir um teto em dólares quando o agente informa o custo, ou `--max-tokens` para limitar tokens. Com `--headless`, o Yokai escreve a saída no terminal. Se a fase não começar, rode `yokai doctor --probe` e consulte o [guia de diagnóstico](/docs/yokai/troubleshooting).
