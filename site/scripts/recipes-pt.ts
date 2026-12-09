import type { Recipe } from "../src/data/recipes";
const sensorNames: Record<string, string> = {
  "rust-cargo-fmt": "Formatação com rustfmt",
  "rust-cargo-clippy": "Avisos do Clippy",
  "rust-cargo-test": "Testes com todos os recursos",
  "rust-cargo-llvm-cov": "Cobertura mínima com LLVM",
  "rust-cargo-audit": "Auditoria local do Cargo",
  "node-package-manager-present": "Gerenciador de pacotes no PATH",
  "node-eslint": "ESLint",
  "node-typecheck": "Tipos com TypeScript",
  "node-build": "Build de produção",
  "node-test": "Testes unitários",
  "node-vitest": "Testes com Vitest",
  "node-vitest-coverage": "Cobertura mínima com Vitest",
  "node-vp-check": "Verificações do Vite+",
  "node-vp-test": "Testes com Vite+",
  "node-vp-coverage": "Cobertura com Vite+",
  "node-vp-build": "Build com Vite+",
  "node-playwright": "Suíte do Playwright",
  "node-playwright-smoke": "Testes rápidos com Playwright",
  "node-npm-audit": "Auditoria offline com npm",
  "node-pnpm-audit": "Auditoria offline com pnpm",
  "python-ruff": "Lint com Ruff",
  "python-mypy": "Tipos com mypy",
  "python-pytest": "Testes com pytest",
  "python-pytest-cov": "Cobertura mínima com pytest",
  "go-fmt": "Formatação com gofmt",
  "go-vet": "Análise com go vet",
  "go-test": "Testes dos pacotes Go",
  "go-test-cover": "Cobertura mínima em Go",
  "docs-markdown-links": "Links locais em Markdown",
  "docs-astro-check": "Verificação de conteúdo Astro",
};
const sensorDescriptions: Record<string, string> = {
  "rust-cargo-fmt": "Falha quando algum arquivo difere da saída do rustfmt.",
  "rust-cargo-clippy": "Roda o Clippy em todos os alvos e recursos, e falha com qualquer aviso.",
  "rust-cargo-test": "Roda os testes unitários e de integração com todos os recursos ligados.",
  "rust-cargo-llvm-cov": "Falha quando a cobertura de linhas fica abaixo do mínimo, com o --fail-under-lines do próprio cargo-llvm-cov.",
  "rust-cargo-audit": "Confere os avisos de segurança do Rust em uma base local. Nunca busca na rede e nunca muda o lockfile.",
  "node-package-manager-present": "Falha quando não há pnpm, bun nem npm no PATH. Nunca instala nada.",
  "node-eslint": "Roda o ESLint pelo gerenciador de pacotes que detectar (pnpm, bun ou npm), sem --fix.",
  "node-typecheck": "Roda tsc --noEmit pelo gerenciador de pacotes detectado.",
  "node-build": "Roda o build de produção. Fica separado dos testes, então uma falha de compilação aponta o 30-build.",
  "node-test": "Roda npm test com --runInBand. Para pnpm ou bun, troque o comando com o mesmo padrão de detecção.",
  "node-vitest": "Roda vitest run, nunca vitest puro, para o modo watch não travar a execução.",
  "node-vitest-coverage": "Falha abaixo do mínimo definido em coverage.thresholds, sem script extra para ler o resultado.",
  "node-vp-check": "Roda vp check para formatação, lint e tipos, sem --fix.",
  "node-vp-test": "Roda vp test fora do modo watch.",
  "node-vp-coverage": "Roda vp test run --coverage. Os mínimos ficam no vite.config.ts.",
  "node-vp-build": "Roda vp build. Fica separado dos testes, então uma falha de compilação aponta o 50-vp-build.",
  "node-playwright": "Roda playwright test pelo gerenciador de pacotes detectado. Instale os navegadores na preparação.",
  "node-playwright-smoke": "Roda os testes marcados com @smoke. Deixe os testes de ponta a ponta depois dos unitários na ordem dos arquivos.",
  "node-npm-audit": "Confere os avisos de segurança em um cache local. Preencha o cache com um npm audit online na preparação.",
  "node-pnpm-audit": "Roda pnpm audit --offline. Preencha os avisos ao montar a imagem.",
  "python-ruff": "Roda ruff check só para lint, sem --fix.",
  "python-mypy": "Confere os tipos com o rigor configurado no projeto. Instale as ferramentas na preparação, não no sensor.",
  "python-pytest": "Roda os testes sem mínimo de cobertura. Fica separado do sensor de cobertura, então uma falha aponta o 30-pytest.",
  "python-pytest-cov": "Falha abaixo do mínimo de cobertura, com o --cov-fail-under do próprio pytest. O mínimo padrão é 80, definido por PYTEST_COV_FAIL_UNDER.",
  "go-fmt": "Falha quando o gofmt reescreveria algum arquivo.",
  "go-vet": "Roda go vet no módulo inteiro. Baixe os módulos na preparação, não no sensor.",
  "go-test": "Roda os testes de todos os pacotes sem mínimo de cobertura. Fica separado do sensor de cobertura.",
  "go-test-cover": "Falha abaixo do mínimo de cobertura, com o go tool cover. O mínimo padrão é 80, definido por GO_COVER_MIN.",
  "docs-markdown-links": "Confere os links locais de arquivos .md com mlc --offline. URLs remotas são ignoradas.",
  "docs-astro-check": "Confere as coleções de conteúdo e o frontmatter do Astro. Não é um build de produção.",
};
const requirements: Record<string, string> = {
  rustfmt: "Instale o componente rustfmt.",
  clippy: "Instale o componente Clippy.",
  "cargo-llvm-cov": "Disponibilize cargo-llvm-cov no PATH.",
  "cargo-audit": "Prepare Cargo.lock e a base local de avisos do cargo-audit.",
  "pnpm, bun, or npm": "Disponibilize pnpm, Bun ou npm no PATH.",
  ESLint: "Instale ESLint nas dependências do projeto.",
  TypeScript: "Instale TypeScript nas dependências do projeto.",
  "package.json build": "Defina o script build no package.json.",
  "package.json test": "Defina o script test no package.json.",
  Vitest: "Instale Vitest nas dependências do projeto.",
  "vp executable": "Disponibilize o executável vp no PATH.",
  Playwright: "Instale o Playwright e os navegadores antes de executar.",
  "npm with a lockfile": "Prepare o lockfile e o cache local de avisos do npm.",
  "pnpm with an offline": "Prepare o cache local de avisos do pnpm.",
  "ruff installed": "Instale Ruff no PATH.",
  "mypy installed": "Instale e configure mypy no projeto.",
  "pytest installed": "Instale pytest no ambiente do projeto.",
  "pytest-cov": "Instale pytest-cov no ambiente do projeto.",
  "mlc available": "Disponibilize mlc no PATH.",
  "Astro project": "Disponibilize o comando astro check no projeto.",
};
export function localRecipe(r: Recipe) {
  if (r.kind === "sandbox")
    return {
      title: "Sandbox " + r.stack + " · " + r.launcher + " · " + r.agent,
      description:
        "Imagem Linux do projeto para rodar o " +
        r.agent +
        " e as verificações de " +
        r.stack +
        ".",
      requirements: [
        r.launcher === "apple"
          ? "Use macOS 26 em Apple Silicon com o serviço Apple Container ativo."
          : "Abra o Docker Desktop e entre na conta do sbx.",
        "Na primeira execução, deixe o acesso ao GitHub liberado para o Yokai baixar a versão Linux dele (ou defina YOKAI_LINUX_BINARY).",
        r.agent === "cursor"
          ? "Inclua cursor-agent no PATH da imagem. A receita para até o binário estar disponível."
          : "Autentique o agente dentro da sandbox.",
      ],
    };
  const title = sensorNames[r.id];
  if (!title || !sensorDescriptions[r.id])
    throw Error("Missing Portuguese recipe: " + r.id);
  return {
    title,
    description: sensorDescriptions[r.id],
    requirements: [
      "Prepare as ferramentas e dependências do projeto " + r.stack + ".",
      ...r.requirements.slice(1).map((line) => {
        const found = Object.entries(requirements).find(([key]) =>
          line.includes(key),
        );
        if (!found) throw Error("Untranslated prerequisite: " + line);
        return found[1];
      }),
    ],
  };
}
