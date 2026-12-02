# Como o Koi funciona

Koi é um projeto que reúne ferramentas para trabalhar com agentes de código. Elas usam uma pasta no repositório para que você possa trocar de ferramenta e continuar a mesma tarefa.

## O que passa de uma sessão para outra

Você pediu testes para dois casos de uma API: um pedido existe, o outro não. O primeiro teste passa e você fecha o chat. De onde o próximo agente deve continuar?

<figure class="harvest-figure">
<figcaption>Como retomar o segundo teste</figcaption>
<ol class="harvest-path">
<li><strong>Primeira sessão</strong><span>O agente registra qual teste passou e o commit que contém a mudança.</span></li>
<li><strong>No repositório</strong><span>O arquivo da fase guarda o resultado. O quadro em <code>.koi/run/BOARD.json</code> indica o caso que falta.</span></li>
<li><strong>Nova sessão</strong><span>O agente confere o teste no código e continua pelo caso do pedido inexistente.</span></li>
</ol>
</figure>

Esse registro permite retomar o trabalho dias ou semanas depois. Se trocar de máquina, leve a branch e os arquivos da execução.

## Duas ferramentas, a mesma pasta

O [Junji](/docs/junji) roda dentro do agente que você usa para programar. Ele lê o repositório, ajuda a montar o plano e registra as fases no quadro `.koi/run/BOARD.json`. Para fazer uma fase por vez, peça `/junji next` no chat.

O [Yokai](/docs/yokai) entra quando as fases já estão preparadas. Ele lê o mesmo quadro, chama um agente para executar o trabalho e confere o resultado com os scripts que você revisou. Dá para começar só com o Junji e acrescentar o Yokai quando quiser deixar as fases rodando.

Você define o que precisa de revisão humana. Por exemplo, pode deixar o agente implementar e testar uma migração e reservar a sua aprovação para a fase que altera o contrato público da API. Também pode escolher um modelo econômico para as mudanças repetitivas e outro para a parte mais difícil. As [faixas de modelos do Yokai](/docs/yokai/models) permitem combinar modelos e ferramentas de agente (os *harnesses*, como Codex e Claude Code) para cada tipo de fase.

## Abra o próximo chat

Peça ao agente que consulte o quadro para encontrar a próxima fase. Em `.koi/run/CONTEXT.md` ficam os comandos de verificação. O arquivo da fase conta o que passou, e `NOTES.md` guarda os recados para quem continuar. Quando você aceita a entrega, o Junji pode escrever o resultado na documentação do projeto e encerrar o trabalho. As configurações reutilizáveis continuam em `.koi/`.

Experimente o [prompt da primeira fase](/guia). Se o projeto já tem um quadro, veja [como retomar o trabalho](/docs/koi/resume).

Veja [como configurar o projeto](/docs/koi/configuration) para definir testes obrigatórios e instruções que todo agente deve seguir.

## Próximas cartas

- [![](/art/verbs/junji-card.webp) Junji · Preparar uma mudança no seu agente](/docs/junji)
- [![](/art/verbs/yokai-card.webp) Yokai · Rodar as fases preparadas](/docs/yokai)
