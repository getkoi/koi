# Diagnóstico do Yokai

Comece com `yokai doctor --probe` no projeto e no ambiente escolhidos. Localize a primeira verificação com falha.

| Sintoma | O que conferir |
| --- | --- |
| Agente indisponível | Executável no PATH e login no host ou na sandbox. |
| Sensores ausentes | Scripts reais em `.koi/sensors/` e revisão da cobertura. |
| Imagem ausente | Tag configurada, receita e resultado da compilação. |
| Fase aguarda uma pessoa | Revise a ação e as instruções permanentes. |
| Limite de consumo atingido | Confira o histórico e o orçamento antes de retomar. |

Se o código já mudou, confira o diff e o commit para evitar repetir a alteração. O [guia de recuperação](/docs/architecture/recovery) explica como localizar o diagnóstico salvo.
