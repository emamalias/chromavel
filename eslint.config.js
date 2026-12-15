// Shared ESLint configuration for every workspace package.
// Rules: docs/development/coding-standards.md#typescript-and-react
// TODO(TD-21): move to ESLint 10 once eslint-plugin-jsx-a11y supports it.
import js from "@eslint/js";
import jsxA11y from "eslint-plugin-jsx-a11y";
import reactHooks from "eslint-plugin-react-hooks";
import simpleImportSort from "eslint-plugin-simple-import-sort";
import { defineConfig, globalIgnores } from "eslint/config";
import globals from "globals";
import tseslint from "typescript-eslint";

import { noHardCodedStrings } from "./tools/src/no-hard-coded-strings.ts";

export default defineConfig(
  globalIgnores([
    "**/dist/",
    "**/dist-test-hooks/",
    "**/test-results/",
    "**/playwright-report/",
    "**/node_modules/",
    "target/",
    "packages/engine-client/wasm/",
    "packages/engine-client/wasm-test-hooks/",
    "packages/engine-client/src/generated/",
  ]),
  js.configs.recommended,
  {
    files: ["**/*.{ts,tsx}"],
    extends: [tseslint.configs.strictTypeChecked, tseslint.configs.stylisticTypeChecked],
    languageOptions: {
      parserOptions: { projectService: true, tsconfigRootDir: import.meta.dirname },
    },
  },
  {
    files: ["**/*.tsx"],
    extends: [reactHooks.configs.flat["recommended-latest"], jsxA11y.flatConfigs.strict],
    languageOptions: { globals: globals.browser },
  },
  {
    // No user-visible string outside the message catalogs (NFR-94, SPEC-EDT-010 TR-9).
    files: ["**/*.tsx"],
    ignores: ["**/*.test.tsx"],
    rules: noHardCodedStrings,
  },
  {
    plugins: { "simple-import-sort": simpleImportSort },
    rules: {
      "simple-import-sort/imports": "error",
      "simple-import-sort/exports": "error",
      // Named exports only; files a tool requires to default-export opt out locally.
      "no-restricted-exports": ["error", { restrictDefaultExports: { direct: true } }],
    },
  },
  {
    // Classic scripts served as they are, such as the pre-paint theme script.
    files: ["apps/web/public/**/*.js"],
    languageOptions: { globals: globals.browser, sourceType: "script" },
  },
  {
    // Tool configuration files are required to default-export and run in Node.
    files: ["**/*.config.{js,ts}"],
    languageOptions: { globals: globals.node },
    rules: { "no-restricted-exports": "off" },
  },
);
