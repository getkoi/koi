# Segurança e privacidade

O agente age sem pedir confirmação. O que o Yokai e o conector dele, o Tori, guardam, o que escondem dos logs e dos arquivos no commit, e o que continua sendo responsabilidade sua.

O Koi foi feito para execuções sem supervisão. Isso define o que ele pede e o que ele guarda.

## Atenção: o agente não pergunta

O agente age sem pedir confirmação. Ele pode editar qualquer arquivo do repositório e rodar qualquer comando que o seu usuário pode rodar. Não há pedidos de permissão nem configuração para ligá-los: numa execução sem supervisão não há quem responda.

A rede de segurança é o gate e o Git. Cada fase passa pelos seus sensores e vira um commit que você pode revisar ou reverter. Se isso não basta para o seu projeto, rode o Yokai em uma [sandbox](/docs/architecture/sandbox) ou em um branch descartável.

Os turnos só de leitura são a exceção. O juiz, o diagnóstico da recuperação e os jobs de proposta do setup só podem ler, buscar e fazer fetch. O Yokai recusa os outros pedidos de ferramenta deles.

Versões antigas tinham a flag `--permission` e a configuração `permission:`. As duas saíram. Tire a flag dos scripts. Uma chave `permission:` que sobrou carrega com um aviso de uma linha e some na próxima vez que o setup salvar.

## O seu ambiente

O agente herda o seu ambiente: variáveis, credenciais e ferramentas com login feito. Isso é de propósito. O agente precisa disso para compilar, testar e chamar os serviços que o projeto usa. O Yokai não filtra nada. Se uma credencial não deve ficar ao alcance de um agente, não a exporte no shell que inicia o Yokai, ou use uma sandbox.

## O que o Tori guarda

O Tori é a parte do Yokai que conversa com o agente. Ele não salva prompts, conteúdo de arquivos nem o seu ambiente. Por padrão, o único arquivo que ele grava é `.koi/run/live-session.json`: o id da sessão do agente em andamento, o nome do agente e o papel, para um turno interrompido poder se religar. No macOS e no Linux, só o seu usuário consegue ler esse arquivo. Uma sessão só é religada pelo mesmo agente, no mesmo papel.

O próprio Yokai grava os registros da execução em `.koi/run/`, que vão para o commit: o quadro, os planos das fases, o `FEEDBACK.md`, os registros da recuperação, a lista de sessões e o registro de custo. O identificador da sessão fica de fora: o setup o coloca no `.gitignore` do repositório, então um id de sessão nunca entra num commit.

### Uma exceção, só quando você pede: o log do ACP

`--acp-log <arquivo>` grava o tráfego entre o Tori e o agente durante uma execução, para depurar um adaptador com problema. É o único jeito de o Tori gravar prompts e código em disco, e fica desligado se você não passar a flag: não há configuração nem variável de ambiente para ele. O arquivo contém os seus prompts, conteúdo de arquivos e diffs. Os segredos são mascarados como descrito abaixo; o resto não. O Yokai avisa ao começar, recusa um caminho dentro do repositório ou da pasta de trabalho e limita o tamanho do arquivo. Veja [Depurar um adaptador de agente](/docs/yokai/debugging).

## O que fica fora dos logs e dos arquivos no commit

Antes que qualquer coisa que o agente diga chegue ao terminal, a um log de CI ou a um arquivo no commit, o Tori limpa o texto:

- Remove sequências de controle do terminal (cores, títulos de janela, movimentos de cursor) e mantém quebras de linha e tabulações.
- Troca por `[redacted]` os valores de variáveis de ambiente cujo nome parece segredo (contém `KEY`, `TOKEN`, `SECRET`, `PASSWORD`, `PASS` ou `CREDENTIALS`). Valores com menos de oito caracteres ficam como estão.
- Troca por `[redacted]` formatos comuns de token: chaves `sk-` da OpenAI e da Anthropic, tokens do GitHub, do Slack, do GitLab e do npm, ids de chave de acesso da AWS e tokens `Bearer`.

Isso vale para as mensagens e o raciocínio do agente, os títulos das chamadas de ferramenta, os caminhos de arquivos e as prévias de diff, os planos, os avisos, a saída de erro do adaptador do agente, tudo o que o Yokai imprime no modo headless, o texto que o Yokai grava em `FEEDBACK.md`, `RECOVERY.md` e `.koi/run/saves/` e cada linha de um [log do ACP](/docs/yokai/debugging).

É o melhor esforço possível. Não pega um segredo sem nome ou formato reconhecível, e não mexe no que o próprio agente grava em arquivos ou coloca em commits. Revise os diffs antes de fazer push.

## O que o Tori não oferece ao agente

O ACP permite que o agente peça ao cliente para ler e gravar arquivos, abrir terminais ou fazer uma pergunta ao usuário. O Tori não oferece nada disso. O agente usa as próprias ferramentas no repositório. Um cliente no meio não o confinaria, e numa execução sem supervisão não há quem responda a uma pergunta. [Tori, o conector](/docs/architecture/tori) lista o que o Tori aceita do protocolo e por que o resto ficou de fora.

## O binário do agente

O Yokai roda primeiro o binário ACP do agente que está no seu `PATH`, então um agente que você mesmo gerencia continua sob o seu controle. Se não houver, ele roda uma versão que você instalou com `koi agents install`. Uma execução nunca baixa, instala ou atualiza um agente, e nenhuma chamada `npx` busca um pacote sem versão fixa.

O koi só instala o que consegue conferir: um sha256 do registry ACP ou da release do agente no GitHub, ou, para agentes npm, uma versão exata com os scripts de instalação desligados e a integridade do npm registrada. Sem um checksum confiável, ele recusa. Os downloads são só HTTPS, instaladores e scripts de instalação nunca rodam, e as entradas do arquivo não podem cair fora da pasta do agente. O próprio Tori não tem código de rede nem de instalação: ele inicia o programa que recebe. Veja [Agentes](/docs/koi/agents).

## Conferido a cada mudança

Essas garantias são testadas, não só prometidas. Toda mudança no koi roda verificações automáticas que falham se o Tori passar a gravar um arquivo novo, abrir um log do ACP que ninguém pediu, falar com a rede, ganhar uma dependência não declarada ou um recurso experimental do protocolo, oferecer ao agente acesso a arquivos ou terminal, rodar o agente por um shell, ganhar código de instalação ou download, instalar um agente durante uma execução, rodar um `npx -y` sem versão fixa, ou deixar um segredo plantado chegar ao terminal ou a um arquivo no commit.

## Dependências

Toda mudança no código Rust roda o `cargo deny` no CI. Ele falha se houver uma vulnerabilidade conhecida ou um crate sem manutenção na base RustSec, uma licença fora da lista permitida ou uma dependência vinda de outro lugar que não o crates.io. As regras ficam no [`deny.toml`](https://github.com/getkoi/koi/blob/main/deny.toml), junto com cada exceção aceita e o motivo. Os workflows fixam cada GitHub Action num commit completo, e o Dependabot propõe atualizações para os crates Rust, as actions e o site.

## Relatar uma vulnerabilidade

Veja o [SECURITY.md](https://github.com/getkoi/koi/blob/main/SECURITY.md) no repositório.
