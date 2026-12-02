# Yokai

Yokai é o programa opcional que lê um plano preparado pelo Junji, chama um agente de código e confere as alterações no repositório.

<figure class="harvest-figure">
<figcaption>Quem faz o quê durante uma fase</figcaption>
<ol class="harvest-path">
<li><strong>Você prepara</strong><span>Escolhe a fase e revisa os comandos que vão verificar o código.</span></li>
<li><strong>O agente implementa</strong><span>O Yokai chama o agente escolhido. Ele lê o plano da fase e altera os arquivos do projeto.</span></li>
<li><strong>O Yokai confere</strong><span>Confere os testes, o commit e o quadro. Uma falha mantém a fase em aberto.</span></li>
</ol>
</figure>

Se uma fase exigir sua aprovação, o Yokai espera sua autorização antes de iniciá-la. Quando o plano terminar, experimente o resultado e decida se a entrega está pronta.

[Como o Yokai funciona](/docs/architecture/phases) mostra como o supervisor chama um agente via ACP e verifica a fase antes de avançar.

## Primeira execução

Comece no repositório que contém o plano. Você precisa de Git, de um agente autenticado e dos comandos usados para verificar as mudanças. O Yokai funciona com Claude, Codex, Cursor e OpenCode.

1. [Prepare o projeto](/docs/yokai/preparation). Instale o Yokai, escolha o agente e o ambiente e revise as fases.
2. [Confira os sensores](/docs/yokai/sensors). Veja quais scripts vão rodar e o que cada um verifica.
3. [Execute uma fase](/docs/yokai/run). Confira o resultado. Se fechar o terminal, esse mesmo guia mostra como retomar o trabalho.

Para consultar uma opção do terminal, abra a [referência de comandos](/docs/yokai/cli). Se a execução parar antes do esperado, procure o sintoma no [guia de diagnóstico](/docs/yokai/troubleshooting).

Para escolher modelos, ajustar limites ou mudar uma opção só nesta execução, veja [Configurar o Yokai](/docs/yokai/configuration).

## Próximas cartas

- [![](/art/verbs/refine-card.webp) refine · Preparar o quadro](/docs/junji/refine)
- [![](/art/verbs/review-card.webp) review · Revisar a entrega](/docs/junji/review)
