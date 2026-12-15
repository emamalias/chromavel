// Vite configuration for apps/web (ADR-011).
// `--mode test-hooks` builds against the test-hooks engine (SPEC-ENG-003, "M1.3 subset")
// into `dist-test-hooks/`; that build is for end-to-end tests and is never deployed.
/// <reference types="vitest/config" />
import react from "@vitejs/plugin-react";
import { defaultClientConditions, defineConfig } from "vite";

export default defineConfig(({ mode }) => {
  const testHooks = mode === "test-hooks";
  return {
    plugins: [react()],
    // Selects the `test-hooks` branch of `#engine-wasm` in packages/engine-client/package.json.
    resolve: { conditions: [...(testHooks ? ["test-hooks"] : []), ...defaultClientConditions] },
    worker: { format: "es" },
    build: { outDir: testHooks ? "dist-test-hooks" : "dist", target: "es2023" },
    // Playwright runs `e2e/`.
    // Component tests opt into jsdom per file (`@vitest-environment jsdom`).
    test: { include: ["src/**/*.test.{ts,tsx}"], setupFiles: ["./src/test/setup.ts"] },
  };
});
