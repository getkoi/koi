# Glossário

As palavras que o Junji e o Yokai usam, o que cada uma quer dizer e a palavra com que ela costuma ser confundida.

| Termo | O que significa | Não confunda com |
| --- | --- | --- |
| Koi | O sistema inteiro e a convenção da pasta `.koi/`. | O comando `koi`, que instala, atualiza e confere as skills e o Yokai, e move os cartões do quadro |
| Junji | A skill do método que o seu agente carrega. Doze verbos. | Yokai, o programa |
| Yokai | O programa que executa fases sem supervisão e as verifica. | A skill auxiliar `/yokai`, que só prepara sensores, tiers e sandboxes |
| Tori | A biblioteca dentro do Yokai que conversa com os agentes por ACP. | O adaptador ACP, a peça do lado do agente |
| Agente | A ferramenta de código que faz o trabalho: Claude Code, Codex, Cursor CLI, OpenCode, Google Antigravity. | Modelo, o LLM que o agente usa |
| Registry ACP | A lista pública de agentes ACP e das releases deles. O `koi agents install` instala a partir dela, com checksum. | O seu `PATH`, que sempre tem prioridade |
| Agente verificado | Um dos cinco agentes que o koi testa: `claude`, `codex`, `cursor`, `opencode`, `antigravity`. Os outros ids do registry são não verificados. | Um agente instalado |
| Trabalho (effort) | Uma mudança, do `begin` ao `consolidate`. Os arquivos dela ficam em `.koi/run/`. | Effort, a opção de nível de raciocínio de um modelo |
| Fase | Um pedaço do trabalho pequeno o bastante para ser verificado sozinho. Um cartão no quadro. | Ato, uma parte da fase |
| Quadro | `.koi/run/BOARD.json`: o `nextAction` e os cartões das fases em ordem. Execuções antigas em Markdown usam `BACKLOG.md`. | O plano, que explica o porquê |
| Barra de verificação | Os comandos em `CONTEXT.md` que toda fase precisa passar. | Um sensor, que é um script |
| Sensor | Um script em `.koi/sensors/` que roda uma verificação. Saída 0 quer dizer que passou. | O gate |
| Gate | O resultado de todos os sensores juntos: verde só se todos passarem. | Uma fase com aprovação |
| Fase com aprovação | Um cartão com `"gated": true`. Nunca roda sem a aprovação explícita de uma pessoa. | O gate |
| Ato | Plan, Build ou Seal: as três partes de uma fase no Yokai. | Iteração |
| Iteração | Um turno do coder, depois os sensores e, se estiverem verdes, um turno do juiz. | `/junji iterate`, que acrescenta fases |
| Juiz | Um turno de agente somente leitura que revisa o diff de uma iteração. Pode bloquear, nunca aprovar. | `/junji review`, que revisa uma branch inteira |
| Turno | Um prompt para o agente e o trabalho dele até parar. | Sessão, a conversa ACP em que o turno roda |
| Contrato | Os quatro fatos que o Yokai confere depois de uma fase: cartão `done`, commit novo, gate verde, árvore limpa. | O relato do agente |
| Tier | Uma faixa de capacidade para uma fase: low, medium, high ou ultra. | Um modelo |
| Pasta do projeto | `.koi/`, mantida entre um trabalho e outro. | A pasta de trabalho, `.koi/run/`, apagada pelo `consolidate` |

O glossário completo da execução está em [Vocabulário da execução](/docs/yokai/glossary).

## Próximas cartas

- [![](/art/verbs/refine-card.webp) refine · Ver como as fases entram no quadro](/docs/junji/refine)
- [![](/art/verbs/next-card.webp) next · Acompanhar uma fase pelas verificações](/docs/junji/next)
