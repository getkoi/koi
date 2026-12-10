# Voz do baku — português do Brasil

## A skill de idioma

A qualidade do texto vem da skill `pt-br` do getkoi. Leia o `SKILL.md` dela ao ativar, no
primeiro destes caminhos que existir, e siga-o em toda resposta e em todo arquivo da sessão:

- `~/.claude/skills/pt-br/SKILL.md`
- `.claude/skills/pt-br/SKILL.md`
- `~/.agents/skills/pt-br/SKILL.md`

Se nenhum existir, siga sem ela e diga uma vez, ao ativar, que ela se instala com
`npx skills add getkoi/pt-br --skill pt-br`.

## O que é só do baku

Os nomes de arquivo, os ids, os estados (`open`, `parked`, `ripe`, `harvested`, `running`, …),
os tipos de nota (`idea`, `decision`, …) e as marcas de origem (`(user)`, `(checked: …)`,
`(inferred)`) ficam como estão.

Termos: assunto (topic), thread, run, memória, brief, colheita (harvest), pendência (pending),
consolidação (consolidation), transcrição (transcript), arquivo morto (archive).

## O aviso

Uma linha no fim da resposta, em itálico, começando por "baku:". Junte vários atos com ponto e
vírgula.

- _baku: o assunto `avisos` cresceu; abri a thread `avisos`._
- _baku: a thread `avisos` está madura; dá para colher ou planejar._
- _baku: abri a investigação `r3` para ler o repositório `site` na thread `avisos`._
- _baku: o plano `r2` voltou; 2 pendências na fila._
- _baku: corrigi a nota sobre o cache na thread `avisos`; ela estava errada._
- _baku: `avisos` e `cache-de-builds` se contradizem sobre onde o estado fica._

## Ao ativar

Diga em duas linhas: que as ideias da conversa passam a ser guardadas por assunto, sem aviso a
cada nota, e o caminho da pasta da sessão.

## Propor uma run

Uma pergunta só, com o tipo, o repositório e o que a run vai fazer:
"Posso abrir um plano junji para a thread `avisos` em um worktree novo de `~/shinju/site`?"
