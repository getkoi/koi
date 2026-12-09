# Recuperação

Quando uma fase não cumpre o contrato, o Yokai não para na hora. Ele corrige o registro, ou pede a um turno somente leitura que diagnostique a falha e escolha a próxima ação. Todo caminho termina na mesma conferência do contrato.

Muitas falhas de fase são pequenas. O agente esqueceu de pôr um arquivo no commit, uma pasta de build ficou na árvore, ou os sensores passaram e o cartão nunca foi marcado como `done`. Parar por isso desperdiça uma noite de trabalho sem ninguém olhando. A recuperação resolve esses casos, e mesmo assim se recusa a declarar algo pronto por conta própria.

A recuperação vem ligada:

```yaml
# .koi/yokai.yml
recovery: true    # false para a execução na primeira falha
```

## O ciclo

1. **Acontece uma falha.** Uma conferência do contrato falha, o Build não converge ou uma fase trava, ou seja, não avança em duas execuções seguidas.
2. **Repair, quando só falta registro.** Se o gate está verde, o Yokai roda um turno de Repair.
3. **Diagnose, em todos os outros casos.** Se o gate está vermelho, ou o Repair não resolveu, um turno de Diagnose lê a falha e indica a próxima ação: `fix`, `repair` ou `grant_build`.
4. **O contrato de novo.** O supervisor confere o contrato outra vez. Se a fase ainda não terminou, o ciclo continua.

<figure class="diagram" aria-labelledby="dg-recovery-caption">
<figcaption id="dg-recovery-caption">Todo caminho de recuperação termina no contrato</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-recovery-caption">
<svg viewBox="0 0 560 376" width="560" height="376" role="img" aria-labelledby="dg-recovery-title dg-recovery-desc">
<title id="dg-recovery-title">Repair, Diagnose, Fix e outro Build</title>
<desc id="dg-recovery-desc">Uma falha de contrato ou de Build vai para o Repair quando o gate está verde e só falta registro, e para o Diagnose nos outros casos. O Diagnose escolhe uma de três ações: repair, corrigir os arquivos da execução ou conceder outro Build. Repair, Fix e o novo Build terminam com o supervisor verificando o contrato de novo.</desc>
<defs><marker id="dg-recovery-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="168" y="24" width="224" height="48" rx="4"/>
<text class="dg-label" x="280" y="48">Falha de contrato ou Build</text>
<path class="dg-line" d="M280 76V96H80V116" marker-end="url(#dg-recovery-head)"/>
<path class="dg-line" d="M280 96H480V116" marker-end="url(#dg-recovery-head)"/>
<text class="dg-note" x="168" y="84">gate verde, só registro</text>
<text class="dg-note" x="392" y="84">outros casos</text>
<rect class="dg-box" x="0" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="144">Repair</text>
<rect class="dg-box" x="400" y="120" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="144">Diagnose</text>
<path class="dg-line" d="M396 144H164" marker-end="url(#dg-recovery-head)"/>
<text class="dg-note" x="280" y="132">repair</text>
<path class="dg-line" d="M520 172V212" marker-end="url(#dg-recovery-head)"/>
<text class="dg-note is-start" x="528" y="192">fix</text>
<path class="dg-line" d="M440 172V196H280V212" marker-end="url(#dg-recovery-head)"/>
<text class="dg-note" x="360" y="184">grant_build</text>
<rect class="dg-box" x="200" y="216" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="240">Novo Build</text>
<rect class="dg-box" x="400" y="216" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="240">Fix nos arquivos</text>
<path class="dg-line" d="M80 172V308" marker-end="url(#dg-recovery-head)"/>
<path class="dg-line" d="M280 268V308" marker-end="url(#dg-recovery-head)"/>
<path class="dg-line" d="M480 268V308" marker-end="url(#dg-recovery-head)"/>
<rect class="dg-box is-solid" x="0" y="312" width="560" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="336">Verifica o contrato de novo</text>
</svg>
</div>
</figure>

## Os três turnos

| Turno | O que pode editar | O que faz |
| --- | --- | --- |
| Repair | Commits, `.gitignore`, o status do cartão | Faz o commit de uma entrega que ficou para trás, ignora ruído regenerável (`node_modules/`, `dist/`, caches) com `git rm --cached`, ou marca o cartão como `done` quando o gate está verde e o commit já existe. Nunca toca no código do produto e nunca usa amend |
| Diagnose | Nada, é somente leitura | Lê o `FEEDBACK.md`, os saves anteriores e a falha, e devolve uma linha de JSON como `{"next": "fix", "diagnosis": "...", "guide": null}`. Não pode parar a execução. Se a resposta não puder ser interpretada, o Yokai concede outro Build |
| Fix | Arquivos em `.koi/`, o quadro e as notas, `.gitignore` | Conserta a própria execução: um caminho de sensor errado, um arquivo de fase quebrado, uma regra de ignore que falta. Mudanças no código do produto são do Build |

Um Build concedido pula o Plan e roda um orçamento inteiro de Build, orientado pelo `guide` que o Diagnose escreveu. No cockpit, ele parece um Build qualquer.

Esses turnos usam tiers de modelo próprios. Diagnose (papel `triage`), Repair e Fix usam a faixa `ultra` por padrão. Baixe com `roles.triage.tier`, `roles.repair.tier` ou `roles.fix.tier`.

## Reabrir um cartão concluído

Se o gate fica vermelho depois do Seal, o supervisor reabre só aquele cartão como `todo` e volta o `nextAction` para `/junji next` na mesma gravação. A próxima execução entra na fase de novo.

O Seal já trocou a `description` do cartão pelo resultado, então um cartão reaberto não recupera o escopo original. O escopo continua em `.koi/run/phases/phase-NN-*.md`, que o Plan reaproveita porque o arquivo existe.

## Registros e limites

Cada episódio de recuperação é um save: um arquivo Markdown em `.koi/run/saves/` (`0001.md`, `0002.md` e assim por diante) com o que falhou, o diagnóstico, o que foi tentado e o resultado. O `.koi/run/RECOVERY.md` é o índice. Saves são registros, não cópias da árvore: "voltar" significa entrar de novo na execução a partir dos arquivos atuais, e não restaurar uma árvore antiga.

| O que para a recuperação | Detalhe |
| --- | --- |
| O limite de ciclos | 3 ciclos de Diagnose por fase em cada execução. A execução para com `recovery did not resolve <phase> after 3 cycle(s)`. Mude com `recovery_cycles`, ou use `unlimited`. Uma nova execução zera a contagem da fase |
| `--max-cost` ou `--max-tokens` | Só se você definir |
| Uma interrupção | Você apertou `x` |
| `--guarded` | A recuperação não roda |

## Exemplo

A P3 passa pelo Seal, e a conferência do contrato encontra `dist/` sem commit. O gate está verde, então o Yokai roda o Repair. O agente acrescenta `dist/` ao `.gitignore`, faz um commit novo e informa `{"decision": "ignored dist/ build output", "why": "regenerated by npm run build", "pointer": "a1b2c3d"}`. O contrato passa na conferência seguinte, e a P3 termina. O `.koi/run/saves/0001.md` registra o episódio.

## O que pode dar errado

| O que você vê | O que fazer |
| --- | --- |
| O Diagnose concede Build sem parar e os sensores continuam vermelhos | Leia `.koi/run/saves/` e o `FEEDBACK.md`. O plano da fase pode estar errado, ou a verificação pode mostrar uma falha real de design. Corrija o plano e rode de novo, e defina `--max-cost` para noites sem ninguém olhando |
| O Repair deixa um caminho sujo | Ele se recusa a adivinhar sobre arquivos que parecem código do produto. O Diagnose assume. Se continuar incerto, faça o commit ou apague o arquivo você mesmo |
| Você quer que a execução falhe logo | Defina `recovery: false`. Aí qualquer falha de contrato ou de Build para a execução na hora |
