import { defineConfig } from "vitest/config";

// Tests run without the site's Vite plugins (content generation, Start, Nitro).
export default defineConfig({
  test: { include: ["src/**/*.test.ts", "scripts/**/*.test.ts"] },
});
