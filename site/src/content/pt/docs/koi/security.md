# Segurança e privacidade

O agente age sem pedir confirmação. O que o koi faz para proteger você, o que ele não faz, o que continua sendo responsabilidade sua e como relatar uma vulnerabilidade.

O Koi foi feito para execuções sem supervisão. O agente trabalha no seu repositório, com o seu ambiente, e ninguém responde a um pedido de confirmação no meio da madrugada. Esta página diz com clareza onde o koi protege você e onde o trabalho fica com você.

## O que o koi faz

- **Não guarda prompts, código nem ambiente.** O Tori, a parte do Yokai que conversa com o agente, não salva prompts, conteúdo de arquivos nem o seu ambiente. O único arquivo que ele grava é `.koi/run/live-session.json`: o id da sessão do agente em andamento, o nome do agente e o papel, para um turno interrompido poder se religar. No macOS e no Linux, só o seu usuário consegue ler esse arquivo, e o setup o coloca no `.gitignore`, então um id de sessão nunca entra num commit.
- **Não envia telemetria.** O koi não informa nada sobre você, o seu código ou as suas execuções. A única chamada de rede que ele faz por conta própria é uma checagem de release, no máximo uma vez por dia, num terminal interativo: ele lê a lista pública de releases e avisa quando o `koi update` tem novidade. CI, execuções headless e a sandbox pulam essa checagem, e `KOI_NO_UPDATE_CHECK` a desliga.
- **O Tori não faz chamadas de rede.** Ele inicia o programa do agente que recebe e conversa com ele pela entrada e saída padrão. Não tem código de rede, download nem instalação.
- **Remove sequências de controle do terminal.** Antes que qualquer coisa que o agente diga chegue ao terminal, a um log de CI ou a um arquivo que o Yokai grava (`FEEDBACK.md`, `RECOVERY.md`, `.koi/run/saves/`), o Tori remove cores, títulos de janela, movimentos de cursor e limpezas de tela, e mantém quebras de linha e tabulações. O texto do agente nunca controla o seu terminal.
- **Instala agentes só com checksum conferido, nunca durante uma execução.** O `koi agents install` confere um sha256 do registry ACP ou da release do agente, ou, para agentes npm, fixa uma versão exata com os scripts de instalação desligados e a integridade registrada. Sem um checksum confiável, ele recusa. Os downloads são só HTTPS, instaladores nunca rodam e as entradas do arquivo não podem cair fora da pasta do agente. Uma execução usa primeiro o agente do seu `PATH`, depois um que você instalou; nunca baixa, instala ou atualiza um. Veja [Agentes](/docs/koi/agents).
- **Lembra os agentes de manter credenciais fora dos commits.** Em quatro pontos de cada fase, os prompts pedem aos agentes que confiram as mudanças da fase em busca de credenciais e que segurem um commit que carregue uma. [A checagem de segredos, com franqueza](#a-checagem-de-segredos-com-franqueza), abaixo, diz quanto isso vale, e [Como o Yokai executa uma fase](/docs/architecture/phases#credenciais-fora-do-commit) mostra onde fica cada camada.

Essas garantias são testadas, não só prometidas. Toda mudança no koi roda verificações automáticas que falham se o Tori passar a gravar um arquivo novo, falar com a rede, ganhar uma dependência não declarada ou um recurso experimental do protocolo, oferecer ao agente acesso a arquivos ou terminal, rodar o agente por um shell, ganhar código de instalação ou download, instalar um agente durante uma execução, rodar um `npx -y` sem versão fixa, ou deixar passar uma sequência de controle do terminal plantada. Toda mudança no código Rust também roda o `cargo deny`, que falha com uma vulnerabilidade conhecida ou um crate sem manutenção, uma licença fora da lista permitida ou uma dependência de fora do crates.io. As regras e cada exceção aceita ficam no [`deny.toml`](https://github.com/getkoi/koi/blob/main/deny.toml).

## O que o koi não faz

- **Não filtra o ambiente que o agente herda.** O agente recebe as suas variáveis, credenciais e ferramentas com login feito. Isso é de propósito: ele precisa delas para compilar, testar e chamar os serviços que o projeto usa.
- **Não pede confirmação.** O agente pode editar qualquer arquivo do repositório e rodar qualquer comando que o seu usuário pode rodar. Não há pedidos de permissão nem configuração para ligá-los: numa execução sem supervisão não há quem responda. Os turnos só de leitura são a exceção: o juiz, o diagnóstico da recuperação e os jobs de proposta do setup só podem ler, buscar e fazer fetch. Versões antigas tinham a flag `--permission` e a configuração `permission:`; as duas saíram.
- **Não filtra nem esconde segredos no que o agente diz ou grava.** Tudo o que o koi repassa vem do seu próprio agente e dos seus próprios sensores, no seu terminal e no seu repositório. Uma credencial que o agente imprime aparece como está, e uma que ele grava num arquivo fica na sua árvore de trabalho.
- **Não controla o que o agente envia ao próprio provedor.** O agente lê os seus arquivos e conversa com o modelo dele nos termos dele. O que ele envia, e o que o provedor guarda, é entre você e esse provedor.
- **Não varre o repositório nem o histórico.** A checagem de segredos olha só as mudanças da fase atual.
- **Não guarda log do tráfego.** Nenhum registro da conversa com o agente é gravado em lugar nenhum.

O ACP também permite que o agente peça ao cliente para ler e gravar arquivos, abrir terminais ou fazer uma pergunta ao usuário. O Tori não oferece nada disso: o agente usa as próprias ferramentas, e um cliente no meio não o confinaria. [Tori, o conector](/docs/architecture/tori) lista o que ele aceita do protocolo.

## Suas responsabilidades

O koi dá ao agente o acesso que você dá ao koi. Estas são as partes que só você pode fazer.

1. **Escolha o ambiente em que roda.** O agente herda tudo: cada variável exportada, cada ferramenta de linha de comando com login feito, cada arquivo que o seu usuário lê. Inicie o Yokai num shell que tenha só o que o projeto precisa.
2. **Use ali credenciais de privilégio mínimo e vida curta.** Um token restrito a um repositório e que expira amanhã faz muito menos estrago num log vazado do que um token pessoal com acesso total. Prefira o menor escopo que o build e os testes aceitam.
3. **Use a sandbox quando não confiar no repositório ou na tarefa.** Uma [sandbox](/docs/architecture/sandbox) roda o agente num contêiner Linux só com o que você colocou lá. Um branch descartável limita o que chega ao seu histórico.
4. **Revise os commits antes de fazer push ou merge.** Cada fase vira um commit que você pode ler e reverter. Nada chega a um remoto a menos que as suas diretrizes permanentes ou você mesmo façam o push.
5. **Rode um scanner de segredos no seu gate e na CI, e ligue o secret scanning e a proteção de push do seu host Git.** Essas são as checagens determinísticas. A checagem dos próprios agentes é um lembrete; um scanner nos [seus sensores](/docs/yokai/sensors) e a proteção de push no host são o que de fato barram uma credencial.
6. **Mantenha os agentes atualizados e siga a política de segurança de cada provedor.** Rode `koi agents update` para os agentes que o koi instalou e atualize os que você mesmo gerencia. Os termos do próprio provedor decidem o que acontece com o código que o agente lê.
7. **Mantenha seguros os seus dispositivos, repositórios e backups.** Os registros da execução em `.koi/run/` vão para o commit com o resto do repositório, então ficam tão seguros quanto os lugares onde esse repositório mora.
8. **Se uma credencial aparecer num log ou num commit, troque-a na hora.** Revogar primeiro está certo, mas não deixa o histórico seguro: o valor vazado ainda revela nomes, formatos e padrões. Crie uma nova e, se a sua política pedir, limpe o histórico.
9. **Antes de tornar um repositório público, varra o histórico.** Um segredo que entrou num commit e saiu meses atrás continua em cada clone. Varra todos os commits, não só a árvore atual.

## A checagem de segredos, com franqueza

O koi não filtra segredos, então pede aos agentes que os mantenham fora dos commits, em quatro camadas em cada fase:

1. **O coder** cita um segredo pelo nome da variável, nunca pelo valor, e confere as próprias mudanças antes de terminar cada turno.
2. **O juiz** trata uma credencial numa linha adicionada, ou num arquivo novo, como achado bloqueante. O Build roda de novo.
3. **O Seal** confere só as mudanças preparadas para o commit (staged) antes de commitar. Um arquivo que não deve ser versionado, como `.env`, fica de fora e vai para o `.gitignore`. Um valor colado no código segura o commit e manda a fase de volta ao Build.
4. **A recuperação** nunca faz commit por cima desse achado. O Diagnose concede outro Build para removê-lo.

O escopo é só a mudança da fase atual: nunca o repositório inteiro, nunca o histórico. Ela procura credenciais, não bugs nem vulnerabilidades.

Isso é influência sobre um agente, não garantia. Um agente pode deixar passar uma credencial, julgá-la mal ou pular o passo. A garantia vem das checagens determinísticas das suas responsabilidades acima: um scanner de segredos no seu gate e na CI, e a proteção de push no seu host Git.

## Relatar uma vulnerabilidade

Relate em particular, como descreve o [SECURITY.md](https://github.com/getkoi/koi/blob/main/SECURITY.md) no repositório. Não abra uma issue pública.
