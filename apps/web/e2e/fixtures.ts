// The `test` of the application-shell suites (SPEC-EDT-010). Without a GPU, as on CI's
// runners, Firefox offers neither WebGPU nor WebGL2, so the unsupported-device check
// (FR-30) correctly stops the application before the shell appears. The shell does not
// draw yet, so on such a machine these suites stand in for the graphics capability by
// defining an empty `navigator.gpu`; where WebGPU or WebGL2 exists they change nothing.
// `compositor.spec.ts` uses it too and skips where no renderer starts (TD-29).
import { test as base } from "@playwright/test";

export { expect, type Locator, type Page } from "@playwright/test";

/** The stand-in, for pages a test opens itself. */
export function standInGraphics() {
  if ("gpu" in navigator) return;
  const probe = document.createElement("canvas").getContext("webgl2");
  if (probe !== null) {
    probe.getExtension("WEBGL_lose_context")?.loseContext();
    return;
  }
  Object.defineProperty(Navigator.prototype, "gpu", { value: {}, configurable: true });
}

export const test = base.extend<{ standInGraphics: undefined }>({
  standInGraphics: [
    async ({ page }, use) => {
      await page.addInitScript(standInGraphics);
      await use(undefined);
    },
    { auto: true },
  ],
});
