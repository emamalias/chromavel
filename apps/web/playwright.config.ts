// End-to-end tests of apps/web (testing-strategy.md). Each suite runs against a
// production build served by `vite preview`. Against `dist/`: `engine.spec.ts`
// (SPEC-EDT-010 T-18), `routes.spec.ts` (T-9), `commands.spec.ts` (FR-15 – FR-20),
// `editor.spec.ts` (T-10, T-13), `unsupported.spec.ts` (T-16), `theme.spec.ts` (T-12) and
// `layout-shift.spec.ts` (T-14). Against the test-hooks build `dist-test-hooks/`, which has
// the development routes and the pseudo-locale: `test-hooks.spec.ts` (T-19),
// `script.spec.ts` and `bridge-performance.spec.ts` (SPEC-ENG-003 T-3, T-4, T-9),
// `dev-engine.spec.ts` (the development panel of SPEC-ENG-003 section 8),
// `compositor.spec.ts` (SPEC-RND-001 T-13, SPEC-AST-001 T-5, SPEC-TYP-001 T-6 – T-9, TD-42),
// `assets.spec.ts` (SPEC-AST-001 T-12 and imports through the job worker),
// `gallery.spec.ts` (FR-35), `a11y.spec.ts` (T-11), `viewport.spec.ts` (SPEC-EDT-001 T-8),
// `snapshots.spec.ts` (T-15) and `pseudo-locale.spec.ts` (T-17); SPEC-EDT-008's
// `clipboard.spec.ts` (T-21, T-22), `shortcuts.spec.ts` (T-23) and `context-menu.spec.ts` (T-24);
// SPEC-EDT-009's `project-storage.spec.ts` (T-24, T-25) and `project-files.spec.ts` (T-26, T-27);
// SPEC-EDT-011's `rulers-guides.spec.ts` (T-23), `snapping.spec.ts` (T-24),
// `command-palette.spec.ts` (T-25, T-26), `rulers-guides-a11y.spec.ts` (T-26) and
// `snapping-performance.spec.ts` (T-29). Build both first:
// `just test-e2e` does.
// The shell suites import `test` from `e2e/fixtures.ts`, which stands in for graphics
// where a browser has none (TD-29).
// CHROMAVEL_E2E_GPU=1 gives headless Chromium the GPU flags WebGPU needs on Linux; it
// needs a real GPU, so CI leaves it unset and the WebGPU comparison is skipped there.
import { defineConfig, devices } from "@playwright/test";

const release = "http://127.0.0.1:4173";
const testHooks = "http://127.0.0.1:4174";
const gpuFlags = process.env.CHROMAVEL_E2E_GPU
  ? {
      launchOptions: {
        args: ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-angle=vulkan"],
      },
    }
  : {};
const browsers = [
  { name: "chromium", use: { ...devices["Desktop Chrome"], ...gpuFlags } },
  { name: "firefox", use: devices["Desktop Firefox"] },
  { name: "webkit", use: devices["Desktop Safari"] },
];

export default defineConfig({
  testDir: "e2e",
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [["list"], ["github"]] : "list",
  use: { trace: "retain-on-failure" },
  projects: browsers.flatMap(({ name, use }) => [
    {
      name,
      testMatch: [
        "engine.spec.ts",
        "routes.spec.ts",
        "commands.spec.ts",
        "editor.spec.ts",
        "unsupported.spec.ts",
        "theme.spec.ts",
        "layout-shift.spec.ts",
        "panels.spec.ts",
        "adjustments.spec.ts",
        "adjustments-a11y.spec.ts",
        "photo-fix.spec.ts",
      ],
      use: { ...use, baseURL: release },
    },
    {
      name: `${name}-test-hooks`,
      testMatch: [
        "test-hooks.spec.ts",
        "script.spec.ts",
        "bridge-performance.spec.ts",
        "dev-engine.spec.ts",
        "compositor.spec.ts",
        "export.spec.ts",
        "assets.spec.ts",
        "gallery.spec.ts",
        "a11y.spec.ts",
        "snapshots.spec.ts",
        "pseudo-locale.spec.ts",
        "viewport.spec.ts",
        "tools.spec.ts",
        "selection.spec.ts",
        "creation.spec.ts",
        "text-editing.spec.ts",
        "layers.spec.ts",
        "properties.spec.ts",
        "properties-text.spec.ts",
        "properties-performance.spec.ts",
        "adjustments.spec.ts",
        "adjustments-performance.spec.ts",
        "properties-a11y.spec.ts",
        "alignment.spec.ts",
        "clipboard.spec.ts",
        "shortcuts.spec.ts",
        "context-menu.spec.ts",
        "project-storage.spec.ts",
        "project-files.spec.ts",
        "projects.spec.ts",
        "autosave.spec.ts",
        "rulers-guides.spec.ts",
        "snapping.spec.ts",
        "command-palette.spec.ts",
        "rulers-guides-a11y.spec.ts",
        "snapping-performance.spec.ts",
      ],
      use: { ...use, baseURL: testHooks },
    },
  ]),
  webServer: [
    {
      command: "vite preview --outDir dist --port 4173 --strictPort --host 127.0.0.1",
      url: release,
      reuseExistingServer: !process.env.CI,
    },
    {
      // Vite allows one preview server per project unless the lock is bypassed.
      command:
        "vite preview --outDir dist-test-hooks --port 4174 --strictPort --host 127.0.0.1 --bypass-lock",
      url: testHooks,
      reuseExistingServer: !process.env.CI,
    },
  ],
});
