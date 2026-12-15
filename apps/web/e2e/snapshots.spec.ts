// SPEC-EDT-010 T-15 (Chromium): visual snapshots of the gallery and the editor in light
// and dark themes. Fonts and rendering differ between machines, so snapshots are compared
// only where CHROMAVEL_E2E_SNAPSHOTS=1 is set: in CI, whose image made the committed
// baselines (open question 1). The "Visual snapshot baselines" workflow regenerates them.
// Test-hooks build.
import { existsSync } from "node:fs";

import { expect, test } from "./fixtures";

import { openEditor } from "./shell";

const enabled = process.env.CHROMAVEL_E2E_SNAPSHOTS === "1";
const updating = process.env.CHROMAVEL_E2E_SNAPSHOTS_UPDATE === "1";

for (const colorScheme of ["light", "dark"] as const) {
  test.describe(`${colorScheme} theme`, () => {
    test.use({ colorScheme, viewport: { width: 1024, height: 768 } });

    test.beforeEach(({ browserName }, testInfo) => {
      test.skip(browserName !== "chromium", "Snapshots are taken in Chromium only");
      test.skip(!enabled, "Set CHROMAVEL_E2E_SNAPSHOTS=1 to compare snapshots");
      const baseline = testInfo.snapshotPath(`${testInfo.title}.png`.replaceAll(" ", "-"));
      test.skip(!updating && !existsSync(baseline), `No baseline yet: ${baseline}`);
    });

    test(`t15 gallery ${colorScheme}`, async ({ page }) => {
      await page.goto("/dev/components");
      await expect(page.getByRole("heading", { level: 1, name: "Components" })).toBeVisible();
      await expect(page).toHaveScreenshot(`t15-gallery-${colorScheme}.png`, { fullPage: true });
    });

    test(`t15 editor ${colorScheme}`, async ({ page }) => {
      await openEditor(page);
      // The status names the engine version, which changes with every release.
      await expect(page).toHaveScreenshot(`t15-editor-${colorScheme}.png`, {
        mask: [page.getByRole("status")],
      });
    });
  });
}
