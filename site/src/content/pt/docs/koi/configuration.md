# Definir as regras do projeto

Uma regra dita só no chat se perde quando as fases rodam sozinhas. Veja onde gravar cada uma: no CONTEXT.md para este trabalho, nas instruções do repositório para todos, ou no .koi/yokai.yml para o jeito de o Yokai rodar.

O Koi lê a configuração de arquivos do repositório, e não existe configuração global. Como cada fase começa com a janela de contexto vazia, ela só segue o que está gravado.

<figure class="diagram" aria-labelledby="dg-rules-caption">
<figcaption id="dg-rules-caption">Uma regra só vale se estiver gravada</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-rules-caption">
<svg viewBox="0 0 560 200" width="560" height="200" role="img" aria-labelledby="dg-rules-title dg-rules-desc">
<title id="dg-rules-title">O caminho de uma regra até as fases</title>
<desc id="dg-rules-desc">O begin lê o AGENTS.md, que vale para todos os trabalhos, e preenche o CONTEXT.md, que vale para este trabalho. Cada fase, no Junji ou no Yokai, lê o CONTEXT.md. Uma regra dita no chat só chega às fases se você pedir para registrá-la no CONTEXT.md.</desc>
<defs><marker id="dg-rules-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="48">AGENTS.md</text>
<text class="dg-note" x="80" y="88">todos os trabalhos</text>
<path class="dg-line" d="M164 48H196" marker-end="url(#dg-rules-head)"/>
<text class="dg-note" x="180" y="8">begin lê</text>
<rect class="dg-box is-solid" x="200" y="24" width="160" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="48">CONTEXT.md</text>
<text class="dg-note is-end" x="264" y="104">este trabalho</text>
<path class="dg-line" d="M364 48H396" marker-end="url(#dg-rules-head)"/>
<text class="dg-note" x="380" y="8">cada fase lê</text>
<rect class="dg-box" x="400" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="480" y="48">Fases</text>
<text class="dg-note" x="480" y="88">Junji e Yokai</text>
<path class="dg-line is-dashed" d="M280 132V76" marker-end="url(#dg-rules-head)"/>
<text class="dg-note is-start" x="296" y="104">peça para registrar</text>
<rect class="dg-box" x="200" y="136" width="160" height="48" rx="4"/>
<text class="dg-label" x="280" y="160">Chat</text>
</svg>
</div>
</figure>

## Onde cada regra vai

| O que você quer | Onde vai | Vale para |
| --- | --- | --- |
| Requisitos, verificações e formato de entrega desta mudança | `.koi/run/CONTEXT.md` | Este trabalho |
| Regras para todas as mudanças futuras | `AGENTS.md` ou o arquivo de instruções do seu agente | Todos os trabalhos |
| Ordem e escopo das fases | `/junji refine`, que grava o `BOARD.json` | Este trabalho |
| Agente, modelos, timeouts e ambiente padrão do Yokai | `.koi/yokai.yml` | Todos os trabalhos |
| Uma configuração do Yokai só para agora | `.koi/run/yokai.yml` | Este trabalho |
| Verificações que o Yokai roda | Scripts em `.koi/sensors/`, revisados no setup | Todos os trabalhos |
| Ferramentas dentro da sandbox | `.koi/Dockerfile.sandbox`, com a tag da imagem em `.koi/yokai.yml` | Todos os trabalhos |

A coluna da direita segue a pasta: o `consolidate` remove `.koi/run/`, e o que fica direto em `.koi/` continua.

## 1. Diga as regras no plano

O `/junji begin` lê as instruções do repositório (`AGENTS.md`, `CLAUDE.md`, `.cursor/rules` e parecidos) e preenche o `.koi/run/CONTEXT.md` com o que encontra. No `/junji plan`, diga quais regras valem para todas as fases:

```text
/junji plan Use os comandos de teste que já existem neste repositório.
Faça commit local e deixe o push comigo.
Mostre como vai verificar cada fase antes de começar.
```

## 2. Confira o CONTEXT.md

| Seção | O que conferir |
| --- | --- |
| Verification bar | Os comandos que precisam passar e a pasta em que cada um roda. `Toolchain` lista o que o `begin` encontrou, e a barra é o que você escolheu |
| Standing overrides | As regras que todo agente precisa seguir, como a branch e a política de push |
| Skills | Os arquivos `SKILL.md` do repositório e os papéis que precisam segui-los (`next`, `coder`, `judge`, `seal`, `design`, `plan`) |
| Deliverable spec model | Onde o `consolidate` grava o documento final, em que formato e com que estrutura |
| Design contract | Aponta para `.koi/run/DESIGN.md` quando a mudança tem interface |

## 3. Guarde o que vale para sempre

O `CONTEXT.md` dura um trabalho. Para manter uma regra nos próximos, escreva-a nas instruções permanentes do repositório, como o `AGENTS.md`, que é onde o próximo `begin` procura.

Um exemplo: a sua equipe nunca faz push a partir de um agente.

1. Escreva "faça commit local, nunca faça push" no `AGENTS.md`, para todo trabalho herdar a regra.
2. No `plan`, peça ao Junji para registrá-la em `CONTEXT.md › Standing overrides`, para valer neste trabalho.
3. Não faça mais nada para o Yokai: o prompt do Seal manda o agente respeitar as diretrizes permanentes, então as fases que rodam sozinhas também seguem a regra.

## Configurações do Yokai

As configurações do Yokai estão em [Configurar o Yokai](/docs/yokai/configuration). As variáveis de ambiente que ele lê, incluindo as do modo sandbox, estão em [Comandos do Yokai](/docs/yokai/cli). [A memória fica no repositório](/docs/architecture/files) lista todos os arquivos e quem grava cada um.

## Se uma regra não for seguida

| O que você vê | O que fazer |
| --- | --- |
| Uma regra dita no chat é ignorada quando as fases rodam sozinhas | Ela só existia no chat. Peça ao agente para registrá-la em Standing overrides |
| A barra lista um comando que ainda não existe | Faça da primeira fase uma fase de preparação que cria o comando. Nenhuma fase passa enquanto ele não existir |
| O Yokai pede para revisar as verificações de novo depois de uma edição no `CONTEXT.md` | Você mudou a seção Verification bar. Edições nas outras seções não pedem revisão |
