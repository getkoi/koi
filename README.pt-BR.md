# koi

[English](README.md) · **Português**

O Koi ajuda agentes de código a levar trabalhos longos de engenharia (ports, migrações, grandes
refatorações, projetos do zero) por muitas sessões. Você define o que muda e como provar que
funciona. O Koi executa as fases, verifica cada uma e só chama você quando precisa de uma decisão
ou quando a entrega está pronta para testar.

- **Junji** guarda o plano, as decisões e o progresso no seu repositório, então qualquer sessão
  ou agente pode seguir com a próxima fase.
- **Yokai** (opcional) executa as fases sozinho, no terminal, num servidor ou no CI, e confere
  cada resultado no disco.

De graça, para sempre, e de código aberto. **Documentação: [getkoi.vercel.app](https://getkoi.vercel.app)**

## Instalar

No macOS ou no Linux:

<!-- x-release-please-start-version -->
```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.6/koi-installer.sh | sh
```
<!-- x-release-please-end -->

```bash
koi setup    # escolha seus agentes de código e instale as skills
koi doctor   # confira a instalação
```

## Usar

No seu projeto, dentro do agente de código:

```text
/junji begin    # analisa o repositório
/junji plan     # define o trabalho e como verificar
/junji refine   # divide em fases
/junji next     # implementa, verifica e faz o commit de uma fase
```

Para deixar o resto rodar sozinho, use `/junji goal`, ou `yokai setup` e depois `yokai` no
terminal.

## Saiba mais

- [Primeira execução](https://getkoi.vercel.app/docs/koi/quickstart)
- [Guia do Junji](https://getkoi.vercel.app/docs/junji/guide)
- [Rodar sozinho](https://getkoi.vercel.app/docs/koi/autonomous)
- [Yokai](https://getkoi.vercel.app/docs/yokai)
- [Resumo dos comandos](https://getkoi.vercel.app/docs/koi/cheatsheet)

## Contribuir

Relatos de bugs e pull requests são bem-vindos. O [CONTRIBUTING.md](CONTRIBUTING.md) explica o
build e as verificações, o [AGENTS.md](AGENTS.md) mapeia o repositório e o
[SECURITY.md](SECURITY.md) diz como relatar uma vulnerabilidade.

## Patrocinar

O Koi não tem plano pago nem paywall. Se ele poupa seu tempo, considere
[patrocinar o autor no GitHub](https://github.com/sponsors/matheusps). É bem-vindo, nunca
obrigatório.

## Licença

[MIT](LICENSE)
