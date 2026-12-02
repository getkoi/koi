# Recuperar uma fase

Se o agente não conseguir avançar, o Yokai pode diagnosticar o problema, reparar registros ou devolver a fase à implementação.

## Identifique a falha

Abra `.koi/run/RECOVERY.md` para encontrar o episódio em `saves/`. Confira o commit e o resultado do sensor. Se o código passou nos testes mas faltou registrar o resultado, a recuperação tenta reparar o quadro.

Uma falha no produto volta para implementação e verificação. Os limites de custo e tokens continuam valendo. Para parar na primeira falha de contrato, configure `recovery: false` no arquivo do Yokai.
