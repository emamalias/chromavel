// Vitest configuration for packages/ui: components are tested in jsdom (SPEC-EDT-010 T-5).
/// <reference types="vitest/config" />
import { defineConfig } from "vite";

export default defineConfig({
  test: { environment: "jsdom", setupFiles: ["./src/test/setup.ts"] },
});
