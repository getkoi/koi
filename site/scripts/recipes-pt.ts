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
        "Imagem Linux do projeto para executar " +
        r.agent +
        " e os testes de " +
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
  if (!title) throw Error("Missing Portuguese recipe: " + r.id);
  return {
    title,
    description:
      "Execute esta verificação na raiz do projeto. O código de saída indica se ela passou.",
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
