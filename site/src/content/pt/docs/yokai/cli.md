# Comandos do Yokai

O executável usa a raiz do repositório e, por padrão, lê o trabalho em `.koi/run/`.

| Comando | Efeito |
| --- | --- |
| `yokai setup` | Abrir a configuração interativa. |
| `yokai doctor --probe` | Conferir arquivos, ambiente e disponibilidade do agente. |
| `yokai --once` | Executar uma fase preparada. |
| `yokai --host` | Executar no host nessa chamada. |
| `yokai --headless` | Enviar a saída em texto para o terminal. |
| `yokai migrate` | Migrar configurações antigas. |

Se você selecionar **Start run** em `yokai setup --once`, a primeira fase já começa. Confira o resultado antes de chamar `yokai --once`, que inicia outra fase disponível.

## Login do agente

Autentique o agente no ambiente em que ele vai executar. Uma conta conectada no host pode precisar de autenticação própria na sandbox. Consulte `yokai --help` para as opções da versão instalada.
