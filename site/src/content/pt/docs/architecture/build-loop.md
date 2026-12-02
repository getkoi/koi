# Verificar uma fase

O Yokai planeja a fase, pede a implementação ao agente e confere o resultado antes de registrar a conclusão.

## Durante a implementação

Os sensores rodam os comandos que o projeto definiu. Se houver falha, a saída identifica a verificação que precisa de correção. O arquivo `.koi/run/FEEDBACK.md` acompanha o trabalho em andamento.

## Ao fechar a fase

O driver verifica o commit, as alterações pendentes e os sensores. Uma falha depois do fechamento pode reabrir a fase. Veja [recuperação](/docs/yokai/recovery) para entender a próxima tentativa.
