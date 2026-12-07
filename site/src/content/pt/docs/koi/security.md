# Segurança e privacidade

O agente age sem pedir confirmação. O que o koi faz para proteger você, o que ele não faz, o que continua sendo responsabilidade sua e como relatar uma vulnerabilidade.

O Koi foi feito para execuções sem supervisão. O agente trabalha no seu repositório, com o seu ambiente, e ninguém responde a um pedido de confirmação no meio da madrugada. Por isso a segurança aqui é dividida: o koi faz um conjunto pequeno de promessas que consegue testar, e o resto fica com você. Esta página traça essa linha.

| | Em uma frase |
| --- | --- |
| [O que o koi faz](#o-que-o-koi-faz) | Não guarda nada, não informa nada e só inicia o agente que você escolheu. |
| [O que o koi não faz](#o-que-o-koi-não-faz) | Ele não fica entre o agente e os seus dados, então não filtra nada. |
| [Suas responsabilidades](#suas-responsabilidades) | O ambiente, as credenciais que estão nele e o que você envia ao remoto. |
| [A checagem de segredos](#a-checagem-de-segredos-com-franqueza) | Quatro lembretes por fase para manter credenciais fora dos commits. Útil, mas não é garantia. |

## Onde o koi fica

Quase tudo o que vem a seguir sai de um fato: o koi roda ao lado do agente, não entre o agente e os seus dados. O Yokai inicia o agente e conversa com ele pelo Tori, o conector, usando a entrada e a saída padrão do agente. O agente então lê os seus arquivos, usa o seu ambiente e chama o provedor do modelo por conta própria, do mesmo jeito que faria se você o tivesse iniciado à mão.

<figure class="diagram" aria-labelledby="dg-trust-caption">
<figcaption id="dg-trust-caption">O koi fica ao lado do agente, não na frente dos seus dados</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-trust-caption">
<svg viewBox="0 0 560 280" width="560" height="280" role="img" aria-labelledby="dg-trust-title dg-trust-desc">
<title id="dg-trust-title">O seu ambiente, o Yokai e o Tori, o agente de código, o provedor dele e o repositório</title>
<desc id="dg-trust-desc">O agente de código herda o seu ambiente inteiro. O Yokai e o Tori trocam mensagens com o agente por ACP, na entrada e saída padrão. O agente chega ao provedor de IA pela rede por conta própria; o koi não está nesse caminho. O Yokai roda os sensores e grava os registros da execução no repositório, e o agente edita e faz commit ali.</desc>
<defs><marker id="dg-trust-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="208" y="16" width="144" height="48" rx="4"/>
<text class="dg-label" x="280" y="40">Seu ambiente</text>
<path class="dg-line" d="M280 68V100" marker-end="url(#dg-trust-head)"/>
<text class="dg-note is-start" x="296" y="84">herdado inteiro</text>
<rect class="dg-box" x="0" y="104" width="144" height="48" rx="4"/>
<text class="dg-label" x="72" y="128">Yokai · Tori</text>
<path class="dg-line" d="M148 128H204" marker-start="url(#dg-trust-head)" marker-end="url(#dg-trust-head)"/>
<text class="dg-note" x="176" y="112">ACP</text>
<rect class="dg-box" x="208" y="104" width="144" height="48" rx="4"/>
<text class="dg-label" x="280" y="128">Agente de código</text>
<path class="dg-line" d="M356 128H412" marker-end="url(#dg-trust-head)"/>
<text class="dg-note" x="384" y="112">rede</text>
<rect class="dg-box" x="416" y="104" width="144" height="48" rx="4"/>
<text class="dg-label" x="488" y="128">Provedor de IA</text>
<path class="dg-line" d="M72 156V212" marker-end="url(#dg-trust-head)"/>
<text class="dg-note is-start" x="88" y="184">sensores, registros</text>
<path class="dg-line" d="M280 156V212" marker-end="url(#dg-trust-head)"/>
<text class="dg-note is-start" x="296" y="184">edita, faz commit</text>
<rect class="dg-box is-solid" x="0" y="216" width="560" height="48" rx="4"/>
<text class="dg-label is-reverse" x="280" y="240">Seu repositório</text>
</svg>
</div>
</figure>

Leia a figura como três afirmações:

- **O koi não tem caminho até o provedor.** O que o agente envia ao modelo, e o que o provedor guarda, nunca passa pelo koi.
- **O ambiente vai direto para o agente.** O koi entrega sem mexer e não fica com cópia.
- **Os dois gravam no seu repositório.** O agente grava a mudança; o Yokai grava os registros da execução e roda os seus sensores. Nada sai da sua máquina pelo koi.

## O que o koi faz

Cada promessa abaixo é pequena o bastante para ser conferida por um teste.

| O koi… | Na prática |
| --- | --- |
| Não guarda prompts, código nem ambiente | O Tori grava um arquivo só, o identificador de sessão descrito abaixo. Nada mais da conversa é armazenado. |
| Não envia telemetria | O koi não informa nada sobre você, o seu código ou as suas execuções. A única chamada de rede dele é a checagem de release, abaixo. |
| Não faz chamadas de rede pelo Tori | O Tori inicia o programa do agente que recebe e conversa com ele pela entrada e saída padrão. Não tem código de rede, download nem instalação. |
| Remove sequências de controle do terminal | Cores, títulos de janela, movimentos de cursor e limpezas de tela saem da saída do agente antes que ela chegue ao seu terminal, a um log de CI ou a um arquivo da execução. Quebras de linha e tabulações ficam. O texto do agente nunca controla o seu terminal. |
| Instala agentes só com checksum conferido | O `koi agents install` recusa um agente que não consegue verificar, e uma execução nunca baixa, instala ou atualiza um. Veja [Registry de agentes](/docs/koi/agent-registry). |
| Lembra os agentes de manter credenciais fora dos commits | Quatro camadas de prompt em cada fase. Veja [A checagem de segredos, com franqueza](#a-checagem-de-segredos-com-franqueza). |

### O único arquivo que o Tori grava

O `.koi/run/live-session.json` guarda o id da sessão do agente em andamento, o nome do agente e o papel, para um turno interrompido poder se religar. Não guarda prompt nem código. No macOS e no Linux, só o seu usuário consegue ler esse arquivo, e o setup o coloca no `.gitignore`, então um id de sessão nunca entra num commit.

### A única chamada de rede que o koi faz

No máximo uma vez por dia, num terminal interativo, o koi lê a lista pública de releases e avisa quando o `koi update` tem novidade. CI, execuções headless e a sandbox pulam essa checagem, e `KOI_NO_UPDATE_CHECK` a desliga.

### Como um agente é instalado

O `koi agents install` confere um sha256 do registry ACP ou da release do agente. Para agentes npm, ele fixa uma versão exata com os scripts de instalação desligados e registra a integridade. Os downloads são só HTTPS, instaladores nunca rodam e as entradas do arquivo não podem cair fora da pasta do agente. Uma execução usa primeiro o agente do seu `PATH`, depois um que você instalou.

### Testado, não só prometido

Toda mudança no koi roda verificações automáticas que falham se o Tori passar a gravar um arquivo novo, falar com a rede, ganhar uma dependência não declarada ou um recurso experimental do protocolo, oferecer ao agente acesso a arquivos ou terminal, rodar o agente por um shell, ganhar código de instalação ou download, instalar um agente durante uma execução, rodar um `npx -y` sem versão fixa, ou deixar passar uma sequência de controle do terminal plantada.

Toda mudança no código Rust também roda o `cargo deny`, que falha com uma vulnerabilidade conhecida ou um crate sem manutenção, uma licença fora da lista permitida ou uma dependência de fora do crates.io. As regras e cada exceção aceita ficam no [`deny.toml`](https://github.com/getkoi/koi/blob/main/deny.toml).

## O que o koi não faz

Cada item abaixo decorre de onde o koi fica. A última coluna diz o que fazer no lugar.

| O koi não… | Por quê | O que cobre isso |
| --- | --- | --- |
| Filtra o ambiente que o agente herda | O agente precisa das suas variáveis, credenciais e ferramentas com login feito para compilar, testar e chamar os seus serviços. | [Escolher o ambiente](#antes-de-rodar) e as credenciais que estão nele. |
| Pede confirmação | Numa execução sem supervisão não há quem responda. O agente pode editar qualquer arquivo do repositório e rodar qualquer comando que o seu usuário pode rodar. | [A sandbox](/docs/architecture/sandbox) e a revisão dos commits. |
| Filtra ou esconde segredos no que o agente diz ou grava | Tudo o que o koi repassa vem do seu próprio agente e dos seus próprios sensores, para o seu terminal e o seu repositório. Um filtro ali seria um palpite. | Um [scanner de segredos](#depois-de-cada-fase) no seu gate e na CI. |
| Controla o que o agente envia ao provedor | O agente conversa com o modelo por conta própria. | Os termos e as configurações do próprio provedor. |
| Varre o repositório ou o histórico | A checagem de segredos olha só as mudanças da fase atual. | Uma [varredura do histórico](#se-uma-credencial-vazar) antes de o repositório ficar público. |
| Guarda log do tráfego | Um log seria o único lugar com a conversa inteira armazenada. | Nada a fazer: não existe log para proteger. |

Dois detalhes:

- **Os turnos só de leitura são a exceção ao "não pede confirmação".** O juiz, o diagnóstico da recuperação e os jobs de proposta do setup só podem ler, buscar e fazer fetch. Versões antigas tinham a flag `--permission` e a configuração `permission:`; as duas saíram.
- **O Tori não oferece ao agente acesso próprio a arquivos nem a terminal.** O ACP permite que o agente peça ao cliente para ler e gravar arquivos, abrir terminais ou fazer uma pergunta ao usuário. O Tori não oferece nada disso: o agente usa as próprias ferramentas, e um cliente no meio não o confinaria. [Tori, o conector](/docs/architecture/tori) lista o que ele aceita do protocolo.

## Suas responsabilidades

O koi dá ao agente o acesso que você dá ao koi. Estas são as partes que só você pode fazer, na ordem em que aparecem.

### Antes de rodar

1. **Escolha o ambiente em que roda.** O agente herda tudo: cada variável exportada, cada ferramenta de linha de comando com login feito, cada arquivo que o seu usuário lê. Inicie o Yokai num shell que tenha só o que o projeto precisa.
2. **Use ali credenciais de privilégio mínimo e vida curta.** Um token restrito a um repositório e que expira amanhã faz muito menos estrago num log vazado do que um token pessoal com acesso total. Prefira o menor escopo que o build e os testes aceitam.
3. **Use a sandbox quando não confiar no repositório ou na tarefa.** Uma [sandbox](/docs/architecture/sandbox) roda o agente num contêiner Linux só com o que você colocou lá. Um branch descartável limita o que chega ao seu histórico.

### Depois de cada fase

4. **Revise os commits antes de fazer push ou merge.** Cada fase vira um commit que você pode ler e reverter. Nada chega a um remoto a menos que as suas diretrizes permanentes ou você mesmo façam o push.
5. **Rode um scanner de segredos no seu gate e na CI, e ligue o secret scanning e a proteção de push do seu host Git.** Essas são as checagens determinísticas. A checagem dos próprios agentes é um lembrete; um scanner nos [seus sensores](/docs/yokai/sensors) e a proteção de push no host são o que de fato barram uma credencial.

### Ao longo do tempo

6. **Mantenha os agentes atualizados e siga a política de segurança de cada provedor.** Rode `koi agents update` para os agentes que o koi instalou e atualize os que você mesmo gerencia. Os termos do próprio provedor decidem o que acontece com o código que o agente lê.
7. **Mantenha seguros os seus dispositivos, repositórios e backups.** Os registros da execução em `.koi/run/` vão para o commit com o resto do repositório, então ficam tão seguros quanto os lugares onde esse repositório mora.
8. **Antes de tornar um repositório público, varra o histórico.** Um segredo que entrou num commit e saiu meses atrás continua em cada clone. Varra todos os commits, não só a árvore atual.

## A checagem de segredos, com franqueza

O koi não filtra segredos, então pede aos agentes que os mantenham fora dos commits. Os prompts levam esse pedido em quatro camadas de cada fase, e um achado em qualquer uma delas manda o trabalho de volta ao Build em vez de para um commit.

<figure class="diagram" aria-labelledby="dg-secrets-caption">
<figcaption id="dg-secrets-caption">Uma credencial tem quatro chances de ser pega antes do commit</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-secrets-caption">
<svg viewBox="0 0 560 216" width="560" height="216" role="img" aria-labelledby="dg-secrets-title dg-secrets-desc">
<title id="dg-secrets-title">Coder, juiz, Seal e recuperação antes do commit</title>
<desc id="dg-secrets-desc">A mudança vai do coder para o juiz, depois para o Seal e então para o commit. Um achado bloqueante do juiz volta para o coder. Quando o Seal segura o commit, a recuperação assume e concede outro Build, que volta para o coder; a recuperação nunca faz commit por cima do achado.</desc>
<defs><marker id="dg-secrets-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="104" height="48" rx="4"/>
<text class="dg-label" x="52" y="48">Coder</text>
<path class="dg-line" d="M108 48H148" marker-end="url(#dg-secrets-head)"/>
<rect class="dg-box" x="152" y="24" width="104" height="48" rx="4"/>
<text class="dg-label" x="204" y="48">Juiz</text>
<path class="dg-line" d="M260 48H300" marker-end="url(#dg-secrets-head)"/>
<rect class="dg-box" x="304" y="24" width="104" height="48" rx="4"/>
<text class="dg-label" x="356" y="48">Seal</text>
<path class="dg-line" d="M412 48H452" marker-end="url(#dg-secrets-head)"/>
<rect class="dg-box is-solid" x="456" y="24" width="104" height="48" rx="4"/>
<text class="dg-label is-reverse" x="508" y="48">Commit</text>
<path class="dg-line is-dashed" d="M204 76V112H76V76" marker-end="url(#dg-secrets-head)"/>
<text class="dg-note" x="140" y="128">achado bloqueante</text>
<path class="dg-line is-dashed" d="M356 76V148" marker-end="url(#dg-secrets-head)"/>
<text class="dg-note is-start" x="372" y="112">segura o commit</text>
<rect class="dg-box" x="304" y="152" width="104" height="48" rx="4"/>
<text class="dg-label" x="356" y="176">Recuperação</text>
<path class="dg-line is-dashed" d="M300 176H28V76" marker-end="url(#dg-secrets-head)"/>
<text class="dg-note" x="164" y="192">concede outro Build</text>
</svg>
</div>
</figure>

| Camada | Olha para | Quando acha uma credencial |
| --- | --- | --- |
| Coder | As próprias mudanças, antes de terminar cada turno | Corrige no mesmo turno. Cita um segredo pelo nome da variável, nunca pelo valor. |
| Juiz | As linhas que o diff adiciona e os arquivos novos | Relata um achado bloqueante com arquivo, linha e tipo de segredo. O Build roda de novo. |
| Seal | Só as mudanças preparadas para o commit (staged), antes de commitar | Um arquivo que não deve ser versionado, como `.env`, fica de fora e vai para o `.gitignore`, e o commit segue. Um valor colado no código segura o commit. |
| Recuperação | O achado que o Seal registrou | Nunca faz commit por cima dele. O Diagnose concede outro Build para remover o valor. |

O que a checagem cobre:

- **Só as mudanças da fase atual.** Nunca o repositório inteiro, nunca o histórico.
- **Só credenciais**: tokens, chaves, senhas. Ela não procura bugs nem vulnerabilidades.
- **Nenhum valor em relatório nenhum.** Um achado cita o arquivo, a linha e o tipo de segredo.

[Como o Yokai executa uma fase](/docs/architecture/phases#credenciais-fora-do-commit) percorre cada camada e o que acontece quando o Seal segura um commit.

> Isso é influência sobre um agente, não garantia. Um agente pode deixar passar uma credencial, julgá-la mal ou pular o passo. A garantia vem das checagens determinísticas das [suas responsabilidades](#depois-de-cada-fase): um scanner de segredos no seu gate e na CI, e a proteção de push no seu host Git.

## Se uma credencial vazar

Quando uma credencial aparece num log, num arquivo da execução ou num commit, trate-a como exposta, mesmo que você tenha percebido rápido.

1. **Troque-a na hora.** Revogue o valor antigo e emita um novo. Só revogar não deixa o histórico seguro: o valor vazado ainda revela nomes, formatos e padrões.
2. **Descubra até onde ela foi.** Uma árvore de trabalho é local. Um commit viaja com cada push, clone, fork e execução de CI que o viu. Um log de CI dura enquanto a CI o guardar.
3. **Limpe o que estiver ao seu alcance.** Remova o valor da árvore, e do histórico se a sua política pedir. Reescrever o histórico não alcança forks, clones nem caches, e é por isso que a troca vem primeiro.
4. **Feche a brecha.** Adicione o scanner ou a proteção de push que teria barrado o vazamento, e reduza o escopo da credencial para o próximo custar menos.

## Relatar uma vulnerabilidade

Relate em particular, como descreve o [SECURITY.md](https://github.com/getkoi/koi/blob/main/SECURITY.md) no repositório. Não abra uma issue pública.
